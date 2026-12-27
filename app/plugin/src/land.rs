//! The lander: how pulled messages enter the corpus, whatever pulled them. Each message is
//! written into a leaf its account declares, unless that leaf already holds a message of the same
//! key (the triage queue's own, the canonical hash, which the caller passes in); then the index
//! runs once, and each account's inbox leaves are tagged `+inbox`, which is what puts mail in the
//! queue.
//!
//! A message reaches a file only through the provenance law. [`Mailbox::batch`] asks the call's
//! [`Received`] about every message and makes no [`Batch`] otherwise, and [`land`] writes a batch;
//! nothing else here or elsewhere writes mail into a maildir.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use sha2::{Digest as _, Sha256};
use suzatary_mail::mail::account::{MailAccount, leaves_query, older_leaf};
use suzatary_mail::outcome::Outcome;
use suzatary_os::present::Present as _;

use crate::{Forged, Received};

mod folder;

pub use folder::{Folder, MaildirError};

/// The identity of a message among the mail a leaf holds.
pub type Key = fn(&[u8]) -> String;

/// Whether a leaf's mail is triage input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Tagged `+inbox` on every landing.
    Inbox,
    /// Searchable, and never queued.
    Kept,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// Lands in `new/`.
    Unseen,
    /// Lands in `cur/`, flagged `S`.
    Seen,
}

/// One message as a pull hands it over: the leaf it names, which the account must declare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub leaf: String,
    pub seen: Seen,
    /// RFC 5322 bytes.
    pub raw: Vec<u8>,
}

/// One account's maildir as the lander sees it: the leaves it declares, and nothing beside them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mailbox {
    /// The account, as the report names it.
    account: String,
    subdir: String,
    /// `<mail root>/<subdir>`.
    root: PathBuf,
    leaves: Vec<(String, Role)>,
}

/// A message that names a leaf its account does not declare. It is named by its place, since
/// the leaf is the plugin's text.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("message {at} names a leaf that {account} does not declare")]
pub struct Undeclared {
    pub account: String,
    /// Its place in the batch, from 0.
    pub at: usize,
}

/// Why a batch was not made.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error(transparent)]
    Forged(#[from] Forged),
    #[error(transparent)]
    Undeclared(#[from] Undeclared),
}

/// An account's older leaves, where a search of older mail lands: for each folder it declares,
/// `older-<slug>` ([`older_leaf`]), each [`Role::Kept`]. A batch of it
/// reaches no inbox leaf, and its landing tags nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Older(Mailbox);

/// Messages for one mailbox, every leaf among its declared ones.
#[derive(Debug)]
pub struct Batch<'m> {
    mailbox: &'m Mailbox,
    messages: Vec<(&'m str, Seen, Vec<u8>)>,
}

/// What a landing did with one batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wrote {
    pub written: usize,
    /// Skipped, since the leaf held a message of the same canonical hash.
    pub held: usize,
}

#[derive(Debug)]
pub struct Landed {
    /// One for each batch, in order.
    pub wrote: Vec<Result<Wrote, MaildirError>>,
    /// Whether the index took them.
    pub indexed: Outcome<()>,
    /// What indexing said, then each account whose inbox could not be tagged.
    pub notmuch: String,
}

/// The index's one command line.
pub trait Index {
    /// What `notmuch <args>` said when it exited zero, else why it did not.
    fn run(&self, args: &[&str]) -> Result<String, String>;
}

impl Mailbox {
    #[must_use]
    pub fn new(
        mail_root: &Path,
        account: impl Into<String>,
        subdir: impl Into<String>,
        leaves: Vec<(String, Role)>,
    ) -> Self {
        let subdir = subdir.into();
        Self {
            account: account.into(),
            root: mail_root.join(&subdir),
            subdir,
            leaves,
        }
    }

    /// An account of the roster, as the sync declares it to the lander: its inbox leaves, then
    /// those it keeps.
    #[must_use]
    pub fn of(mail_root: &Path, account: &MailAccount) -> Self {
        let inbox = account
            .inbox_folders()
            .iter()
            .map(|leaf| (leaf, Role::Inbox));
        let kept = account.kept_folders().map(|leaf| (leaf, Role::Kept));
        Self::new(
            mail_root,
            account.email.to_string(),
            account.subdir.clone(),
            inbox
                .chain(kept)
                .map(|(leaf, role)| (leaf.clone(), role))
                .collect(),
        )
    }

    /// `messages`, each of bytes `received` holds and each leaf found among the declared ones.
    pub fn batch(&self, received: &Received, messages: Vec<Message>) -> Result<Batch<'_>, Refused> {
        received.admit(
            &messages
                .iter()
                .map(|message| &message.raw)
                .collect::<Vec<_>>(),
        )?;
        let messages = messages
            .into_iter()
            .enumerate()
            .map(|(at, Message { leaf, seen, raw })| {
                self.leaves
                    .iter()
                    .find(|(declared, _)| *declared == leaf)
                    .map(|(declared, _)| (declared.as_str(), seen, raw))
                    .ok_or_else(|| Undeclared {
                        account: self.account.clone(),
                        at,
                    })
            })
            .collect::<Result<_, Undeclared>>()?;
        Ok(Batch {
            mailbox: self,
            messages,
        })
    }

    #[must_use]
    pub fn older(&self) -> Older {
        Older(Self {
            leaves: (self.leaves.iter())
                .map(|(leaf, _)| (older_leaf(leaf), Role::Kept))
                .collect(),
            ..self.clone()
        })
    }

    /// `None` when it declares no inbox leaf.
    fn inbox_query(&self) -> Option<String> {
        let inbox: Vec<&str> = self
            .leaves
            .iter()
            .filter(|(_, role)| *role == Role::Inbox)
            .map(|(leaf, _)| leaf.as_str())
            .collect();
        (!inbox.is_empty()).then(|| leaves_query(&self.subdir, &inbox))
    }
}

impl Older {
    /// `messages` under [`Mailbox::batch`]'s laws, each landed read in the older leaf of the
    /// folder it names.
    pub fn batch(&self, received: &Received, messages: Vec<Message>) -> Result<Batch<'_>, Refused> {
        let older = (messages.into_iter())
            .map(|Message { leaf, raw, .. }| Message {
                leaf: older_leaf(&leaf),
                seen: Seen::Seen,
                raw,
            })
            .collect();
        self.0.batch(received, older)
    }

    /// The index query of every older leaf.
    #[must_use]
    pub fn query(&self) -> String {
        let leaves: Vec<&str> = (self.0.leaves.iter())
            .map(|(leaf, _)| leaf.as_str())
            .collect();
        leaves_query(&self.0.subdir, &leaves)
    }
}

impl<'m> Batch<'m> {
    /// Each message with the leaf it lands in, for a reader that lands nothing.
    pub fn leaves(&self) -> impl Iterator<Item = (&str, &[u8])> {
        (self.messages.iter()).map(|(leaf, _, raw)| (*leaf, raw.as_slice()))
    }

    /// No message, for a mailbox whose program wrote its own files and wants them indexed and
    /// tagged.
    #[must_use]
    pub fn empty(mailbox: &'m Mailbox) -> Self {
        Self {
            mailbox,
            messages: Vec::new(),
        }
    }

    /// Write it as [`land`] does, without indexing, handing `written` the bytes of each message
    /// written.
    pub fn write(&self, key: Key, written: impl FnMut(&[u8])) -> Result<Wrote, MaildirError> {
        write(self, key, written)
    }
}

/// Write every batch, index once, then tag each mailbox's inbox leaves. A batch that cannot be
/// written costs that batch alone, and the index still runs for the rest.
pub fn land(index: &impl Index, key: Key, batches: &[Batch<'_>]) -> Landed {
    let wrote = batches
        .iter()
        .map(|batch| write(batch, key, |_| ()))
        .collect();
    let (indexed, said) = match index.run(&["new"]) {
        Ok(said) => (Outcome::Succeeded, said),
        Err(failed) => (Outcome::Failed(()), failed),
    };
    let untagged = batches.iter().filter_map(|batch| {
        let query = batch.mailbox.inbox_query()?;
        index.run(&["tag", "+inbox", &query]).err().map(|failed| {
            format!(
                "tagging {}'s inbox: {}",
                batch.mailbox.account,
                tail(&failed)
            )
        })
    });
    let notmuch = std::iter::once(tail(&said))
        .filter(|line| !line.is_empty())
        .chain(untagged)
        .collect::<Vec<_>>()
        .join("; ");
    Landed {
        wrote,
        indexed,
        notmuch,
    }
}

fn write(
    batch: &Batch<'_>,
    key: Key,
    mut written: impl FnMut(&[u8]),
) -> Result<Wrote, MaildirError> {
    let mut leaves: BTreeMap<&str, (Folder, BTreeSet<String>)> = BTreeMap::new();
    let mut wrote = Wrote {
        written: 0,
        held: 0,
    };
    for (leaf, seen, raw) in &batch.messages {
        let (folder, hashes) = match leaves.entry(leaf) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => {
                let folder = Folder::new(batch.mailbox.root.join(leaf));
                folder.ensure()?;
                let hashes = held(&folder, key)?;
                entry.insert((folder, hashes))
            }
        };
        if !hashes.insert(key(raw)) {
            wrote.held += 1;
            continue;
        }
        let unread = match seen {
            Seen::Unseen => true,
            Seen::Seen => false,
        };
        folder.deliver(&landed_name(raw, unread), unread, raw)?;
        written(raw);
        wrote.written += 1;
    }
    Ok(wrote)
}

/// The last line of some output, as an [`Excerpt`](suzatary_held::excerpt::Excerpt): it is kept in
/// the sync report and read by the agent, so it names no address.
#[must_use]
pub fn tail(text: &str) -> String {
    suzatary_held::excerpt::Excerpt::of(text.trim().lines().next_back().unwrap_or(""))
        .as_str()
        .to_owned()
}

/// A content digest, so landing the same bytes again rewrites one file; notmuch keys its index on
/// the path, so the spelling is fixed.
fn landed_name(raw: &[u8], unread: bool) -> String {
    let digest = hex::encode(&Sha256::digest(raw)[..8]);
    if unread {
        format!("{digest}.ms")
    } else {
        format!("{digest}.ms:2,S")
    }
}

/// The key of every message `folder` holds, whoever wrote it. A file the index moved from `new/`
/// to `cur/` since the listing is not read, which costs at most a second copy.
fn held(folder: &Folder, key: Key) -> Result<BTreeSet<String>, MaildirError> {
    let mut hashes = BTreeSet::new();
    for path in folder.files()? {
        let read = std::fs::read(&path)
            .present()
            .map_err(|error| MaildirError {
                what: "read",
                why: format!("reading {}: {error}", path.display()),
            })?;
        hashes.extend(read.map(|raw| key(&raw)));
    }
    Ok(hashes)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    fn message(subject: &str, body: &str) -> Vec<u8> {
        format!(
            "Date: Mon, 7 Sep 2026 12:00:00 +0000\r\nFrom: ada@example.test\r\n\
             To: bob@example.test\r\nSubject: {subject}\r\n\r\n{body}\r\n"
        )
        .into_bytes()
    }

    /// What a call that received exactly `messages` holds.
    fn received(messages: &[Message]) -> Received {
        let received = Received::default();
        for message in messages {
            received.literal(&message.raw);
        }
        received
    }

    /// A batch of `messages` out of a call that received each.
    fn batch_of(mailbox: &Mailbox, messages: Vec<Message>) -> Batch<'_> {
        mailbox
            .batch(&received(&messages), messages)
            .expect("declared")
    }

    fn key(raw: &[u8]) -> String {
        // The headers' subject stands in for the canonical hash: another body is the same message.
        String::from_utf8_lossy(raw)
            .lines()
            .find(|line| line.starts_with("Subject:"))
            .unwrap_or_default()
            .to_owned()
    }

    fn arriving(leaf: &str, seen: Seen, raw: Vec<u8>) -> Message {
        Message {
            leaf: leaf.to_owned(),
            seen,
            raw,
        }
    }

    /// The index, as the lander asks it: every command line, in order.
    #[derive(Default)]
    struct Asked(RefCell<Vec<Vec<String>>>);

    impl Index for Asked {
        fn run(&self, args: &[&str]) -> Result<String, String> {
            self.0
                .borrow_mut()
                .push(args.iter().map(|arg| (*arg).to_owned()).collect());
            Ok(String::new())
        }
    }

    fn mailbox(root: &Path) -> Mailbox {
        Mailbox::new(
            root,
            "ada@example.test",
            "ada",
            vec![
                ("Inbox".to_owned(), Role::Inbox),
                ("Junk Email".to_owned(), Role::Inbox),
                ("Sent".to_owned(), Role::Kept),
            ],
        )
    }

    /// The files under `root`, by path, with their bytes.
    fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        ["Inbox", "Junk Email", "Sent"]
            .into_iter()
            .flat_map(|leaf| {
                Folder::new(root.join("ada").join(leaf))
                    .files()
                    .expect("listed")
            })
            .map(|path| {
                let bytes = std::fs::read(&path).expect("read");
                (path, bytes)
            })
            .collect()
    }

    #[test]
    fn a_message_whose_canonical_hash_the_leaf_holds_is_skipped() {
        let scratch = suzatary_testkit::scratch("land-held");
        let inbox = Folder::new(scratch.path().join("ada/Inbox"));
        inbox.ensure().expect("made");
        // Another syncer's file of the same headers and another body: one message to triage.
        let first = message("hello", "first copy");
        inbox
            .deliver("1752513600.other", true, &first)
            .expect("written");
        let mailbox = mailbox(scratch.path());
        let batch = batch_of(
            &mailbox,
            vec![
                arriving("Inbox", Seen::Unseen, message("hello", "second copy")),
                arriving("Inbox", Seen::Unseen, message("other", "new")),
                // Held by the leaf, not by the account: Sent holds no `hello`.
                arriving("Sent", Seen::Seen, message("hello", "sent copy")),
            ],
        );
        let landed = land(&Asked::default(), key, &[batch]);
        assert_eq!(
            landed.wrote[0].as_ref().ok(),
            Some(&Wrote {
                written: 2,
                held: 1
            })
        );
        assert_eq!(files(scratch.path()).len(), 3);
    }

    /// Only the inbox leaves reach the queue, and the index runs once, after every batch.
    #[test]
    fn the_index_runs_once_and_tags_only_the_declared_inbox_leaves() {
        let scratch = suzatary_testkit::scratch("land-tags");
        let kept_only = Mailbox::new(
            scratch.path(),
            "bob@example.test",
            "bob",
            vec![("Sent".to_owned(), Role::Kept)],
        );
        let ada = mailbox(scratch.path());
        let batches = [
            batch_of(&ada, vec![arriving("Sent", Seen::Seen, message("a", "b"))]),
            batch_of(&kept_only, Vec::new()),
        ];
        let asked = Asked::default();
        land(&asked, key, &batches);
        assert_eq!(
            asked.0.into_inner(),
            vec![
                vec!["new".to_owned()],
                vec![
                    "tag".to_owned(),
                    "+inbox".to_owned(),
                    "(path:\"ada/Inbox/**\" or path:\"ada/Junk Email/**\")".to_owned()
                ],
            ]
        );
    }

    #[test]
    fn landing_the_same_messages_again_changes_nothing() {
        let scratch = suzatary_testkit::scratch("land-again");
        let mailbox = mailbox(scratch.path());
        let messages = vec![
            arriving("Inbox", Seen::Unseen, message("one", "a")),
            arriving("Junk Email", Seen::Seen, message("two", "b")),
            arriving("Inbox", Seen::Unseen, message("one", "a")),
        ];
        let first = land(
            &Asked::default(),
            key,
            &[batch_of(&mailbox, messages.clone())],
        );
        assert_eq!(
            first.wrote[0].as_ref().ok(),
            Some(&Wrote {
                written: 2,
                held: 1
            })
        );
        let before = files(scratch.path());
        let again = land(&Asked::default(), key, &[batch_of(&mailbox, messages)]);
        assert_eq!(
            again.wrote[0].as_ref().ok(),
            Some(&Wrote {
                written: 0,
                held: 3
            })
        );
        assert_eq!(files(scratch.path()), before);
    }

    /// A plugin names leaves as text, and the lander writes only where the account declares.
    #[test]
    fn a_leaf_the_account_does_not_declare_is_refused_by_place() {
        let scratch = suzatary_testkit::scratch("land-undeclared");
        let messages = vec![
            arriving("Inbox", Seen::Unseen, message("one", "a")),
            arriving("../bob/Inbox", Seen::Unseen, message("two", "b")),
        ];
        let refused = mailbox(scratch.path())
            .batch(&received(&messages), messages)
            .expect_err("undeclared");
        assert_eq!(
            refused,
            Refused::Undeclared(Undeclared {
                account: "ada@example.test".to_owned(),
                at: 1
            })
        );
        assert!(!scratch.path().join("ada").exists());
    }

    /// An older search's answer names the folder it searched, and lands read in that folder's
    /// older leaf: never in an inbox leaf, where it would be tagged and queued for triage.
    #[test]
    fn an_older_answer_lands_read_in_older_leaves_and_never_in_an_inbox_leaf() {
        let scratch = suzatary_testkit::scratch("land-older");
        let older = mailbox(scratch.path()).older();
        let messages = vec![
            arriving("Inbox", Seen::Unseen, message("one", "a")),
            arriving("Junk Email", Seen::Unseen, message("two", "b")),
            arriving("Sent", Seen::Unseen, message("three", "c")),
        ];
        let batch = (older.batch(&received(&messages), messages)).expect("declared folders");
        let asked = Asked::default();
        let landed = land(&asked, key, &[batch]);
        assert_eq!(
            landed.wrote[0].as_ref().ok(),
            Some(&Wrote {
                written: 3,
                held: 0
            })
        );
        assert!(
            files(scratch.path()).is_empty(),
            "a declared leaf was written"
        );
        let landed: Vec<PathBuf> = ["older-inbox", "older-junk-email", "older-sent"]
            .into_iter()
            .flat_map(|leaf| {
                Folder::new(scratch.path().join("ada").join(leaf))
                    .files()
                    .expect("listed")
            })
            .collect();
        assert_eq!(landed.len(), 3, "{landed:?}");
        assert!(
            landed
                .iter()
                .all(|path| path.parent().is_some_and(|dir| dir.ends_with("cur")))
        );
        assert_eq!(asked.0.into_inner(), vec![vec!["new".to_owned()]], "tagged");

        let stray = vec![arriving("Archive", Seen::Seen, message("four", "d"))];
        assert!(matches!(
            older.batch(&received(&stray), stray),
            Err(Refused::Undeclared(_))
        ));
    }

    use proptest::prelude::*;

    /// A message that is the `n`th of a generated set: its subject is unique, so its key is too.
    fn numbered(n: usize, noise: &[u8]) -> Vec<u8> {
        let mut raw = message(&format!("subject {n}"), "body");
        raw.extend(noise);
        raw
    }

    proptest! {
        /// Whatever the server sent and whatever the plugin returns, a batch exists only when every
        /// message is bytes of the call, a refusal names the first that is not, and a landing
        /// writes no file the call did not receive.
        #[test]
        fn a_batch_is_made_only_of_bytes_the_call_received(
            sent in 0..6usize,
            returned in proptest::collection::vec((0..8usize, any::<bool>()), 0..8),
            noise in proptest::collection::vec(any::<u8>(), 0..16),
        ) {
            let scratch = suzatary_testkit::scratch("land-law");
            let mailbox = mailbox(scratch.path());
            let heard = Received::default();
            for n in 0..sent {
                heard.literal(&numbered(n, &[]));
            }
            // `n` below `sent` is a message the server sent; any other is the plugin's own. One
            // more byte makes a sent message another one.
            let messages: Vec<Message> = returned
                .iter()
                .map(|(n, altered)| {
                    let raw = numbered(*n, if *altered { &noise } else { &[] });
                    arriving("Inbox", Seen::Unseen, raw)
                })
                .collect();
            let first_forged = messages.iter().position(|message| {
                !(0..sent).any(|n| numbered(n, &[]) == message.raw)
            });
            let made = mailbox.batch(&heard, messages);
            match (first_forged, made) {
                (None, Ok(batch)) => {
                    let landed = land(&Asked::default(), key, &[batch]);
                    prop_assert!(landed.wrote[0].is_ok());
                }
                (Some(at), Err(Refused::Forged(forged))) => {
                    prop_assert_eq!(forged.at, at);
                    prop_assert!(files(scratch.path()).is_empty());
                }
                (expected, made) => {
                    prop_assert!(false, "expected a forgery at {expected:?}, made {made:?}");
                }
            }
        }
    }
}
