//! The lander: how pulled messages enter the corpus, whatever pulled them. Each message is
//! written into a leaf its account declares, unless that leaf already holds a message of its
//! canonical hash ([`canonical_hash`], the triage queue's own key); then the index runs once,
//! and each account's inbox leaves are tagged `+inbox`, which is what puts mail in the queue.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use suzatary_mail::mail::account::{MailAccount, leaves_query};
use suzatary_mail::mail::imap::{ImapError, Maildir as _, landed_name};
use suzatary_os::present::Present as _;

use crate::folder::Folder;
use crate::mailbox::dedup::canonical_hash;
use crate::sync::tail;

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
/// the leaf is the puller's text.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("message {at} names a leaf that {account} does not declare")]
pub struct Undeclared {
    pub account: String,
    /// Its place in the batch, from 0.
    pub at: usize,
}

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
    pub wrote: Vec<Result<Wrote, ImapError>>,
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

    /// An account of the roster, as its puller declares it to the lander: its inbox leaves. A
    /// Gmail account has none, since lieer tags its own mail.
    #[must_use]
    pub fn of(mail_root: &Path, account: &MailAccount) -> Self {
        let inbox = account.inbox_folders().iter();
        Self::new(
            mail_root,
            account.email.to_string(),
            account.subdir.clone(),
            inbox.map(|leaf| (leaf.clone(), Role::Inbox)).collect(),
        )
    }

    /// `messages`, each leaf found among the declared ones.
    pub fn batch(&self, messages: Vec<Message>) -> Result<Batch<'_>, Undeclared> {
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
            .collect::<Result<_, _>>()?;
        Ok(Batch {
            mailbox: self,
            messages,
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

impl<'m> Batch<'m> {
    /// No message, for a mailbox whose puller wrote its own files and wants them indexed and
    /// tagged.
    #[must_use]
    pub fn empty(mailbox: &'m Mailbox) -> Self {
        Self {
            mailbox,
            messages: Vec::new(),
        }
    }
}

/// Write every batch, index once, then tag each mailbox's inbox leaves. A batch that cannot be
/// written costs that batch alone, and the index still runs for the rest.
pub fn land(index: &impl Index, batches: &[Batch<'_>]) -> Landed {
    let wrote = batches.iter().map(write).collect();
    let indexed = index.run(&["new"]).unwrap_or_else(|failed| failed);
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
    let notmuch = std::iter::once(tail(&indexed))
        .filter(|line| !line.is_empty())
        .chain(untagged)
        .collect::<Vec<_>>()
        .join("; ");
    Landed { wrote, notmuch }
}

fn write(batch: &Batch<'_>) -> Result<Wrote, ImapError> {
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
                let hashes = held(&folder)?;
                entry.insert((folder, hashes))
            }
        };
        if !hashes.insert(canonical_hash(raw)) {
            wrote.held += 1;
            continue;
        }
        let unread = match seen {
            Seen::Unseen => true,
            Seen::Seen => false,
        };
        folder.write(&landed_name(raw, unread), unread, raw)?;
        wrote.written += 1;
    }
    Ok(wrote)
}

/// The canonical hash of every message `folder` holds, whoever wrote it. A file the index moved
/// from `new/` to `cur/` since the listing is not read, which costs at most a second copy.
fn held(folder: &Folder) -> Result<BTreeSet<String>, ImapError> {
    let mut hashes = BTreeSet::new();
    for path in folder.files()? {
        let read = std::fs::read(&path)
            .present()
            .map_err(|error| ImapError::Maildir {
                what: "read",
                why: format!("reading {}: {error}", path.display()),
            })?;
        hashes.extend(read.map(|raw| canonical_hash(&raw)));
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
        inbox
            .write("1752513600.lieer", true, &message("hello", "first copy"))
            .expect("written");
        let mailbox = mailbox(scratch.path());
        let batch = mailbox
            .batch(vec![
                arriving("Inbox", Seen::Unseen, message("hello", "second copy")),
                arriving("Inbox", Seen::Unseen, message("other", "new")),
                // Held by the leaf, not by the account: Sent holds no `hello`.
                arriving("Sent", Seen::Seen, message("hello", "sent copy")),
            ])
            .expect("declared");
        let landed = land(&Asked::default(), &[batch]);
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
            ada.batch(vec![arriving("Sent", Seen::Seen, message("a", "b"))])
                .expect("declared"),
            kept_only.batch(Vec::new()).expect("declared"),
        ];
        let asked = Asked::default();
        land(&asked, &batches);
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
            &[mailbox.batch(messages.clone()).expect("declared")],
        );
        assert_eq!(
            first.wrote[0].as_ref().ok(),
            Some(&Wrote {
                written: 2,
                held: 1
            })
        );
        let before = files(scratch.path());
        let again = land(
            &Asked::default(),
            &[mailbox.batch(messages).expect("declared")],
        );
        assert_eq!(
            again.wrote[0].as_ref().ok(),
            Some(&Wrote {
                written: 0,
                held: 3
            })
        );
        assert_eq!(files(scratch.path()), before);
    }

    /// A puller names leaves as text, and the lander writes only where the account declares.
    #[test]
    fn a_leaf_the_account_does_not_declare_is_refused_by_place() {
        let scratch = suzatary_testkit::scratch("land-undeclared");
        let refused = mailbox(scratch.path())
            .batch(vec![
                arriving("Inbox", Seen::Unseen, message("one", "a")),
                arriving("../bob/Inbox", Seen::Unseen, message("two", "b")),
            ])
            .expect_err("undeclared");
        assert_eq!(refused.at, 1);
        assert!(!scratch.path().join("ada").exists());
    }
}
