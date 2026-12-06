//! The syncer: pull every account, then hand each account to [`suzatary_plugin::land`], which indexes once
//! and tags the inbox leaves. With `crate::older`, the only writer of the maildir and the index.
//!
//! One account's failure is an [`AccountSync`] with a failed outcome, and the run goes on.

use std::path::{Path, PathBuf};

use suzatary_mail::mail::account::{MailAccount, Roster, Sync, folder_slug};
use suzatary_mail::mail::fault::Fault;
use suzatary_mail::mail::imap::{ImapError, Pull, SyncState, window_start};
use suzatary_mail::mail::puller::{Puller, Unpulled};
use suzatary_mail::mail::sync_report::{AccountSync, SyncReport};
use suzatary_mail::outcome::Outcome;
use suzatary_triage::mail::verbs::Backfilled;

use crate::dial::{Dial as _, Granted};
use crate::mailbox::dedup::canonical_hash;
use crate::oauth::TokenStore;
use crate::plugged::{Mailboxes, Plugged, keep_cursor};
use crate::pullers::{Google, LIEER, Lieer, MBSYNC, Mbsync, Microsoft, pull_into};
use suzatary_io_access::run::{Cmd, succeed};
use suzatary_os::present::Present as _;
use suzatary_plugin::Admitted;
use suzatary_plugin::land::{Batch, Index, Mailbox, Wrote, land};

/// The file whose hold a sync and a removed account's mail delete both take, in the sync's own
/// state directory.
#[must_use]
pub fn lock(state_dir: &Path) -> PathBuf {
    state_dir.join("sync.lock")
}

pub struct Syncer {
    accounts: Roster,
    mail_root: PathBuf,
    notmuch: PathBuf,
    /// The index's config, set as `NOTMUCH_CONFIG` on every call when named, so the index a sync
    /// writes is the one the reads ask.
    config: Option<PathBuf>,
    mbsyncrc: PathBuf,
    state_dir: PathBuf,
    tokens: TokenStore,
    grants: crate::google::Grants,
    mailboxes: std::sync::Arc<dyn Mailboxes>,
}

/// One account after its pull.
enum Pulling {
    /// Its puller wrote its files and said how it went.
    Wrote(AccountSync),
    /// A plugin answered, and nothing is written yet.
    Answered(Plugged),
}

/// One account after the provenance law was asked about a plugin's answer.
enum Admitting<'m> {
    Wrote(AccountSync),
    Admitted(Admitted<'m>, PathBuf),
    Refused(String),
}

/// What is left to do for one account once its batch is landed.
enum Owed {
    Done(AccountSync),
    Refused(String),
    /// Keep the cursor if the batch was written.
    Cursor {
        path: PathBuf,
        cursor: Vec<u8>,
        searched: Vec<String>,
    },
}

impl Owed {
    fn settle(self, account: &MailAccount, wrote: Result<Wrote, ImapError>) -> AccountSync {
        let unpulled = |class, said: String| {
            let said = tail(&said);
            failed(account, Unpulled { class, said })
        };
        match (self, wrote) {
            (Owed::Done(synced), _) => synced,
            (Owed::Refused(why), _) => unpulled(Fault::Unclassified, why),
            (Owed::Cursor { .. }, Err(failed)) => unpulled(failed.class(), failed.to_string()),
            (
                Owed::Cursor {
                    path,
                    cursor,
                    searched,
                },
                Ok(Wrote { written, held }),
            ) => match keep_cursor(&path, &cursor) {
                Ok(()) => AccountSync {
                    account: account.email.clone(),
                    outcome: Outcome::Succeeded,
                    tail: tail(&format!(
                        "{written} new, {held} already held; searched {}",
                        searched.join(", ")
                    )),
                },
                Err(why) => unpulled(Fault::Unclassified, why),
            },
        }
    }
}

/// An account whose pull failed as `unpulled` says.
fn failed(account: &MailAccount, Unpulled { class, said }: Unpulled) -> AccountSync {
    AccountSync {
        account: account.email.clone(),
        outcome: Outcome::Failed(class),
        tail: said,
    }
}

impl Index for Syncer {
    fn run(&self, args: &[&str]) -> Result<String, String> {
        said(&self.notmuch(args))
    }
}

impl std::fmt::Debug for Syncer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Syncer")
            .field("mail_root", &self.mail_root)
            .field("accounts", &self.accounts.accounts().len())
            .finish_non_exhaustive()
    }
}

impl Syncer {
    #[must_use]
    pub fn new(
        accounts: Roster,
        mail_root: impl Into<PathBuf>,
        notmuch: impl Into<PathBuf>,
        mbsyncrc: impl Into<PathBuf>,
        state_dir: impl Into<PathBuf>,
        (tokens, grants): (TokenStore, crate::google::Grants),
        mailboxes: std::sync::Arc<dyn Mailboxes>,
    ) -> Self {
        Self {
            accounts,
            mail_root: mail_root.into(),
            notmuch: notmuch.into(),
            config: None,
            mbsyncrc: mbsyncrc.into(),
            state_dir: state_dir.into(),
            tokens,
            grants,
            mailboxes,
        }
    }

    #[must_use]
    pub fn with_config(mut self, config: impl Into<PathBuf>) -> Self {
        self.config = Some(config.into());
        self
    }

    #[must_use]
    pub fn accounts(&self) -> &Roster {
        &self.accounts
    }

    /// Pull every account, index once, tag the leaves that need it, under [`lock`]'s hold, so a
    /// removed account's mail deleted meanwhile is not pulled back.
    #[must_use]
    pub fn sync(&self, today: chrono::NaiveDate) -> SyncReport {
        // A sync that could not take the hold still syncs, and its report says so.
        let held = suzatary_os::durable::hold(&lock(&self.state_dir));
        let unheld = held
            .as_ref()
            .err()
            .map(|failed| format!("the sync's hold could not be taken: {failed}"));
        let since = window_start(today);
        let accounts = self.accounts.accounts();
        let pulled: Vec<Pulling> = (accounts.iter())
            .map(|account| self.pull(account, since))
            .collect();

        let mailboxes: Vec<Mailbox> = (accounts.iter())
            .map(|account| Mailbox::of(&self.mail_root, account))
            .collect();
        let admitted: Vec<Admitting<'_>> = (pulled.into_iter().zip(&mailboxes))
            .map(|(pulling, mailbox)| match pulling {
                Pulling::Wrote(synced) => Admitting::Wrote(synced),
                Pulling::Answered(Plugged { pulled, cursor }) => match pulled.admit(mailbox) {
                    Ok(admitted) => Admitting::Admitted(admitted, cursor),
                    Err(refused) => Admitting::Refused(refused.to_string()),
                },
            })
            .collect();
        let (batches, owed): (Vec<Batch<'_>>, Vec<Owed>) = (admitted.into_iter().zip(&mailboxes))
            .map(|(admitting, mailbox)| match admitting {
                Admitting::Wrote(synced) => (Batch::empty(mailbox), Owed::Done(synced)),
                Admitting::Refused(why) => (Batch::empty(mailbox), Owed::Refused(why)),
                Admitting::Admitted(admitted, path) => (
                    admitted.batch,
                    Owed::Cursor {
                        path,
                        cursor: admitted.cursor,
                        searched: admitted.searched,
                    },
                ),
            })
            .unzip();
        let landed = land(self, canonical_hash, &batches);
        let synced = (accounts.iter().zip(owed).zip(landed.wrote))
            .map(|((account, owed), wrote)| owed.settle(account, wrote))
            .collect();
        SyncReport {
            synced,
            notmuch: landed.notmuch,
            unheld,
        }
    }

    fn notmuch(&self, args: &[&str]) -> Cmd {
        crate::mailbox::indexed_by(Cmd::new(&self.notmuch).args(args), self.config.as_deref())
    }

    /// Pull one account: a built-in puller writes its own files, and a plugin's answer waits for
    /// the landing.
    fn pull(&self, account: &MailAccount, since: chrono::NaiveDate) -> Pulling {
        let maildir = self.mail_root.join(&account.subdir);
        let lieer = |maildir: PathBuf| Lieer {
            program: PathBuf::from(LIEER),
            maildir,
        };
        let puller: Box<dyn Puller> = match &account.sync {
            Sync::Gmail => Box::new(lieer(maildir)),
            Sync::Google => Box::new(Google {
                account: account.email.address().clone(),
                lieer: lieer(maildir),
                grants: self.grants.clone(),
            }),
            Sync::Proton(proton) => Box::new(Mbsync {
                program: PathBuf::from(MBSYNC),
                config: self.mbsyncrc.clone(),
                channel: proton.channel.clone(),
            }),
            Sync::MsImap(ms) => Box::new(Microsoft {
                account: account.clone(),
                declares: ms.clone(),
                maildir,
                state_dir: self.state_dir.clone(),
                dial: Granted::new(self.tokens.clone()),
            }),
            Sync::Plugin(by) => {
                let pulled = Plugged::pull(
                    self.mailboxes.as_ref(),
                    &self.state_dir,
                    (account, by),
                    since,
                );
                return pulled.map_or_else(
                    |unpulled| Pulling::Wrote(failed(account, unpulled)),
                    Pulling::Answered,
                );
            }
        };
        Pulling::Wrote(match puller.pull(since) {
            Ok(tail) => AccountSync {
                account: account.email.clone(),
                outcome: Outcome::Succeeded,
                tail,
            },
            Err(unpulled) => failed(account, unpulled),
        })
    }

    /// `notmuch new`, as a sync runs it, for files written outside a sync.
    pub fn index(&self) -> Result<String, String> {
        said(&self.notmuch(&["new"]))
    }

    /// A one-off widening of the corpus for one server folder, kept out of
    /// the routine sync because it is expensive.
    pub fn backfill(
        &self,
        account: &MailAccount,
        folder: &str,
        subdir: Option<&str>,
        limit: Option<usize>,
    ) -> Result<Backfilled, ImapError> {
        let mut session = Granted::new(self.tokens.clone()).dial(account)?.session()?;
        let leaf = subdir.map_or_else(|| folder_slug(folder), str::to_owned);
        // Its own state, by its leaf: one shared with the routine pull of the same folder would
        // mark the window's messages fetched, and they would never land unread.
        let state = state_file(&self.state_dir, account, Some(&format!("backfill {leaf}")));
        // A backfill owes no flag, so its state is kept as the pull left it.
        let pulled = pull_into(
            &mut session,
            &self.mail_root.join(&account.subdir).join(&leaf),
            &state,
            &Pull::Backfill {
                folder: folder.to_owned(),
                limit,
            },
        )?;
        write_sync_state(&state, &pulled.state)?;
        let fetched = pulled.fetched;
        session.logout()?;
        self.index().map_err(|failed| ImapError::Maildir {
            what: "indexed",
            why: format!(
                "{fetched} messages were written and notmuch could not index them: {failed}"
            ),
        })?;
        Ok(Backfilled {
            account: account.email.to_string(),
            folder: folder.to_owned(),
            fetched,
        })
    }
}

/// Where one leaf's [`SyncState`] is kept under `state_dir`: `key` is the server folder a leaf
/// other than the INBOX pull's is kept for, `None` for INBOX.
pub(crate) fn state_file(state_dir: &Path, account: &MailAccount, key: Option<&str>) -> PathBuf {
    let name = match key {
        None => format!("{}.json", account.slug()),
        Some(folder) => format!("{}-{}.json", account.slug(), folder_slug(folder)),
    };
    state_dir.join(name)
}

pub(crate) fn read_sync_state(path: &Path) -> Result<SyncState, ImapError> {
    let failed = |why: &dyn std::fmt::Display| ImapError::State {
        what: "read",
        why: format!("{}: {why}", path.display()),
    };
    // A state file that is not there is a first sync, which is a fact.
    match std::fs::read_to_string(path)
        .present()
        .map_err(|e| failed(&e))?
    {
        None => Ok(SyncState::default()),
        Some(text) => serde_json::from_str(&text).map_err(|e| failed(&e)),
    }
}

pub(crate) fn write_sync_state(path: &Path, state: &SyncState) -> Result<(), ImapError> {
    let failed = |why: String| ImapError::State { what: "write", why };
    let text = serde_json::to_string_pretty(state).map_err(|e| failed(e.to_string()))?;
    suzatary_os::durable::replace(
        path,
        (text + "\n").as_bytes(),
        suzatary_os::durable::Mode::Private,
    )
    .map_err(|e| failed(format!("{}: {e}", path.display())))
}

/// What `cmd` said on both streams when it exited zero (`gmi` reports progress on stderr), or
/// why it did not. A program that is not there is one failed account, not a crashed sweep.
pub(crate) fn said(cmd: &Cmd) -> Result<String, String> {
    succeed(cmd)
        .map(|ran| format!("{}{}", ran.out(), ran.err()))
        .map_err(|failed| failed.to_string())
}

pub(crate) use suzatary_plugin::land::tail;

#[cfg(test)]
mod tests {
    use super::*;

    /// A plugin's cursor is kept only once its batch is written, so a failed landing is asked
    /// again from the cursor before it.
    #[test]
    fn a_cursor_is_kept_only_when_its_batch_was_written() {
        let dir = suzatary_testkit::scratch("plugged-cursor");
        let account = suzatary_testkit::world::mail::gmail("her@example.test", "her");
        let owed = |name: &str| Owed::Cursor {
            path: dir.path().join(name),
            cursor: b"after".to_vec(),
            searched: vec!["INBOX".to_owned()],
        };
        let unwritten = ImapError::Maildir {
            what: "written",
            why: "the disk is full".to_owned(),
        };
        let lost = owed("lost").settle(&account, Err(unwritten));
        assert!(matches!(lost.outcome, Outcome::Failed(_)));
        assert!(!dir.path().join("lost").exists());

        let wrote = Wrote {
            written: 2,
            held: 1,
        };
        let kept = owed("kept").settle(&account, Ok(wrote));
        assert_eq!(kept.outcome, Outcome::Succeeded);
        assert_eq!(kept.tail, "2 new, 1 already held; searched INBOX");
        assert_eq!(
            std::fs::read(dir.path().join("kept")).ok(),
            Some(b"after".to_vec())
        );
    }

    /// A sync state round-trips, and only a missing one is a first sync: an unreadable state
    /// must not read as one, which would refetch the whole folder.
    #[test]
    fn a_sync_state_round_trips_and_only_a_missing_one_is_a_first_sync() {
        let dir = suzatary_testkit::scratch("sync");
        let path = dir.path().join("her-at-example-test.json");
        assert_eq!(
            read_sync_state(&path).expect("a first sync"),
            SyncState::default()
        );

        let state = SyncState {
            uidvalidity: Some("7".to_owned()),
            synced: [1u32, 2, 3].into_iter().collect(),
            seen_pushed: [1u32].into_iter().collect(),
        };
        write_sync_state(&path, &state).expect("writes");
        assert_eq!(read_sync_state(&path).expect("reads"), state);

        let unreadable = dir.path().join("account.json");
        std::fs::create_dir(&unreadable).expect("a directory where the file belongs");
        assert!(read_sync_state(&unreadable).is_err());
    }
}
