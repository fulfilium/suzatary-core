//! The syncer: pull every account, then hand each account to [`suzatary_plugin::land`], which indexes once
//! and tags the inbox leaves. With `crate::older`, the only writer of the maildir and the index.
//!
//! One account's failure is an [`AccountSync`] with a failed outcome, and the run goes on.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use prodrome_data::instant::Instant;
use suzatary_mail::mail::account::{MailAccount, Roster, Sync};
use suzatary_mail::mail::account_email::AccountEmail;
use suzatary_mail::mail::imap::window_start;
use suzatary_mail::mail::sync_report::{AccountSync, Reach, SyncReport, readings};
use suzatary_mail::outcome::Outcome;

use crate::mailbox::dedup::canonical_hash;
use crate::plugged::{Mailboxes, Plugged, Unpulled, keep_cursor};
use suzatary_io_access::run::{Cmd, succeed};
use suzatary_plugin::land::{Batch, Index, Mailbox, MaildirError, Wrote, land};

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
    mailboxes: std::sync::Arc<dyn Mailboxes>,
}

/// One account after its pull.
enum Pulling {
    /// mbsync wrote its files, and said this.
    Wrote(String),
    /// A plugin answered, and nothing is written yet.
    Answered(Plugged),
}

/// What is left to do for one account once its batch is landed.
enum Owed {
    /// Nothing: mbsync wrote its files, and said this.
    Done(String),
    /// Keep the cursor if the batch was written.
    Cursor {
        path: PathBuf,
        cursor: Vec<u8>,
        searched: Vec<String>,
    },
}

impl Pulling {
    /// The batch to land in `mailbox`, once the provenance law admits it, and what is left after.
    fn admit(self, mailbox: &Mailbox) -> Result<(Batch<'_>, Owed), Unpulled> {
        match self {
            Pulling::Wrote(said) => Ok((Batch::empty(mailbox), Owed::Done(said))),
            Pulling::Answered(Plugged { pulled, cursor }) => {
                let admitted = (pulled.admit(mailbox)).map_err(|refused| refused.to_string())?;
                Ok((
                    admitted.batch,
                    Owed::Cursor {
                        path: cursor,
                        cursor: admitted.cursor,
                        searched: admitted.searched,
                    },
                ))
            }
        }
    }
}

/// What one account's pull came to.
#[derive(Debug, PartialEq, Eq)]
struct Settled {
    said: String,
    reach: Reach,
}

impl Owed {
    /// What the account's pull came to, `wrote` being how the landing of its batch went. A plugin
    /// answers one window of what it was asked for, and says that nothing is left by an empty one.
    fn settle(self, wrote: Result<Wrote, MaildirError>) -> Result<Settled, Unpulled> {
        match self {
            Owed::Done(said) => Ok(Settled {
                said,
                reach: Reach::Whole,
            }),
            Owed::Cursor {
                path,
                cursor,
                searched,
            } => {
                let Wrote { written, held } = wrote.map_err(|failed| failed.to_string())?;
                keep_cursor(&path, &cursor)?;
                Ok(Settled {
                    said: format!(
                        "{written} new, {held} already held; searched {}",
                        searched.join(", ")
                    ),
                    reach: match written + held {
                        0 => Reach::Whole,
                        _ => Reach::Part,
                    },
                })
            }
        }
    }
}

/// The report of an account whose pull said `ran`, or failed with it.
fn reported(account: &MailAccount, ran: Result<String, Unpulled>) -> AccountSync {
    let (outcome, said) = match ran {
        Ok(said) => (Outcome::Succeeded, said),
        Err(Unpulled { fault, why }) => (Outcome::Failed(fault), why),
    };
    AccountSync {
        account: account.email.clone(),
        outcome,
        tail: tail(&said),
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
        mailboxes: std::sync::Arc<dyn Mailboxes>,
    ) -> Self {
        Self {
            accounts,
            mail_root: mail_root.into(),
            notmuch: notmuch.into(),
            config: None,
            mbsyncrc: mbsyncrc.into(),
            state_dir: state_dir.into(),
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
    /// removed account's mail deleted meanwhile is not pulled back. `began` is now, and `before` what the report before this one read.
    #[must_use]
    pub fn sync(
        &self,
        began: Instant,
        today: chrono::NaiveDate,
        before: &BTreeMap<AccountEmail, Instant>,
    ) -> SyncReport {
        // A sync that could not take the hold still syncs, and its report says so.
        let held = suzatary_os::durable::hold(&lock(&self.state_dir));
        let unheld = held
            .as_ref()
            .err()
            .map(|failed| format!("the sync's hold could not be taken: {failed}"));
        let since = window_start(today);
        let accounts = self.accounts.accounts();
        let pulled: Vec<Result<Pulling, Unpulled>> = (accounts.iter())
            .map(|account| self.pull(account, since))
            .collect();

        let mailboxes: Vec<Mailbox> = (accounts.iter())
            .map(|account| Mailbox::of(&self.mail_root, account))
            .collect();
        let (batches, owed): (Vec<Batch<'_>>, Vec<Result<Owed, Unpulled>>) =
            (pulled.into_iter().zip(&mailboxes))
                .map(
                    |(pulled, mailbox)| match pulled.and_then(|pulling| pulling.admit(mailbox)) {
                        Ok((batch, owed)) => (batch, Ok(owed)),
                        Err(why) => (Batch::empty(mailbox), Err(why)),
                    },
                )
                .unzip();
        let landed = land(self, canonical_hash, &batches);
        let (synced, reached): (Vec<AccountSync>, Vec<_>) =
            (accounts.iter().zip(owed).zip(landed.wrote))
                .map(|((account, owed), wrote)| {
                    let settled = owed.and_then(|owed| owed.settle(wrote));
                    let reach = settled
                        .as_ref()
                        .map_or(Reach::Part, |settled| settled.reach);
                    let row = reported(account, settled.map(|settled| settled.said));
                    (row, (account.email.clone(), reach))
                })
                .unzip();
        SyncReport {
            read: readings(before, began, reached, &landed.indexed),
            synced,
            notmuch: landed.notmuch,
            unheld,
        }
    }

    fn notmuch(&self, args: &[&str]) -> Cmd {
        crate::mailbox::indexed_by(Cmd::new(&self.notmuch).args(args), self.config.as_deref())
    }

    /// Pull one account: mbsync writes its own files, and a plugin's answer waits for the landing.
    fn pull(&self, account: &MailAccount, since: chrono::NaiveDate) -> Result<Pulling, Unpulled> {
        match &account.sync {
            Sync::Proton(proton) => said(&mbsync(
                Path::new("mbsync"),
                &self.mbsyncrc,
                &proton.channel,
            ))
            .map(Pulling::Wrote)
            .map_err(Unpulled::from),
            Sync::Plugin(by) => Plugged::pull(
                self.mailboxes.as_ref(),
                &self.state_dir,
                (account, by),
                since,
            )
            .map(Pulling::Answered),
        }
    }

    /// `notmuch new`, as a sync runs it, for files written outside a sync.
    pub fn index(&self) -> Result<String, String> {
        said(&self.notmuch(&["new"]))
    }
}

/// `program`, mbsync, over `channel` of the deployment's `mbsyncrc`. The file is named with `-c`,
/// since which file it reads is a security property.
fn mbsync(program: &Path, config: &Path, channel: &str) -> Cmd {
    // mbsync's `PassCmd` asks the secret store, so it is given what the store reads.
    Cmd::new(program)
        .arg("-c")
        .arg(config)
        .arg(channel)
        .pass(suzatary_io_access::secrets::STORE)
}

/// What `cmd` said on both streams when it exited zero, or why it did not. A program that is not
/// there is one failed account, not a crashed sweep.
pub(crate) fn said(cmd: &Cmd) -> Result<String, String> {
    succeed(cmd)
        .map(|ran| format!("{}{}", ran.out(), ran.err()))
        .map_err(|failed| failed.to_string())
}

pub(crate) use suzatary_plugin::land::tail;

#[cfg(test)]
mod tests {
    use super::*;
    use suzatary_mail::mail::fault::Fault;

    /// mbsync gets the deployment's file and the account's channel alone. The report keeps its last
    /// line, and an exit other than zero is that account's failure.
    #[test]
    fn mbsync_reads_the_named_file_and_its_exit_decides_the_outcome() {
        let dir = suzatary_testkit::scratch("mbsync");
        let account = suzatary_testkit::world::mail::plugged("her@example.test", "her");
        let ran = |body: &str| {
            let program = suzatary_testkit::fake_program(dir.path(), "mbsync", body);
            let cmd = mbsync(&program, Path::new("/etc/mbsyncrc"), "ada");
            reported(&account, said(&cmd).map_err(Unpulled::from))
        };

        let synced = ran("echo reading\necho \"$*\"\n");
        assert_eq!(synced.outcome, Outcome::Succeeded);
        assert_eq!(synced.tail, "-c /etc/mbsyncrc ada");

        let failed = ran("echo cannot reach the server >&2\nexit 1\n");
        assert_eq!(failed.outcome, Outcome::Failed(Fault::Unclassified));
        assert!(
            failed.tail.contains("cannot reach the server"),
            "{}",
            failed.tail
        );
    }

    /// A plugin's cursor is kept only once its batch is written, so a failed landing is asked
    /// again from the cursor before it.
    #[test]
    fn a_cursor_is_kept_only_when_its_batch_was_written() {
        let dir = suzatary_testkit::scratch("plugged-cursor");
        let owed = |name: &str| Owed::Cursor {
            path: dir.path().join(name),
            cursor: b"after".to_vec(),
            searched: vec!["INBOX".to_owned()],
        };
        let unwritten = MaildirError {
            what: "written",
            why: "the disk is full".to_owned(),
        };
        let lost = owed("lost").settle(Err(unwritten));
        assert!(lost.is_err());
        assert!(!dir.path().join("lost").exists());

        let wrote = Wrote {
            written: 2,
            held: 1,
        };
        let kept = owed("kept").settle(Ok(wrote));
        assert_eq!(
            kept.ok(),
            Some(Settled {
                said: "2 new, 1 already held; searched INBOX".to_owned(),
                reach: Reach::Part,
            })
        );
        let empty = Wrote {
            written: 0,
            held: 0,
        };
        let spent = owed("spent").settle(Ok(empty)).ok();
        assert_eq!(spent.map(|settled| settled.reach), Some(Reach::Whole));
        assert_eq!(
            std::fs::read(dir.path().join("kept")).ok(),
            Some(b"after".to_vec())
        );
    }
}
