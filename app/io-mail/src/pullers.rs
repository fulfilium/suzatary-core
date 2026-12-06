//! The four pullers, one per account kind: Microsoft's IMAP, mbsync from the Proton Bridge, and
//! lieer from Gmail on its own grant or on the box's Google grant.

use std::path::{Path, PathBuf};

use suzatary_mail::mail::account::{MailAccount, MsImap};
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::declared::{Declared, Landed, declared, line};
use suzatary_mail::mail::fault::Fault;
use suzatary_mail::mail::imap::{INBOX, ImapError, MarksSeen, Pull, Pulled, Reads, pull, settle};
use suzatary_mail::mail::oauth::Lapse;
use suzatary_mail::mail::puller::{Puller, Unpulled};

use crate::dial::Dial;
use crate::google::{Grants, NotReady};
use crate::sync::{read_sync_state, said, state_file, tail, write_sync_state};
use suzatary_io_access::run::Cmd;
use suzatary_plugin::imap::Heard;
use suzatary_plugin::land::Folder;

/// Looked up on `PATH`, as is [`MBSYNC`].
pub const LIEER: &str = "gmi";
pub const MBSYNC: &str = "mbsync";

/// A Microsoft account: every folder it declares ([`declared`]), each pulled on its own so one
/// that fails costs that folder alone. Sent lands read, so it is searchable and never queued. A
/// declared folder the server does not list fails the pull by name.
pub struct Microsoft<D> {
    pub account: MailAccount,
    pub declares: MsImap,
    /// `<mail root>/<subdir>`.
    pub maildir: PathBuf,
    pub state_dir: PathBuf,
    pub dial: D,
}

impl<D: Dial> Puller for Microsoft<D> {
    fn pull(&self, since: chrono::NaiveDate) -> Result<String, Unpulled> {
        let dialled = self.dial.dial(&self.account)?;
        let mut session = dialled.marking().map_err(ImapError::from)?;
        let listed = session.list()?;
        let landed: Vec<(Declared, Landed)> = declared(&self.declares, since)
            .into_iter()
            .map(|folder| {
                let landed = if folder.listed_in(&listed) {
                    let state = match folder.pull.folder() {
                        INBOX => None,
                        other => Some(other),
                    };
                    sync_folder(
                        &mut session,
                        &self.maildir.join(&folder.leaf),
                        &state_file(&self.state_dir, &self.account, state),
                        &folder.pull,
                    )
                    .map_or_else(Landed::Failed, Landed::Pulled)
                } else {
                    Landed::Unlisted
                };
                (folder, landed)
            })
            .collect();
        let said = line(&landed);
        session.logout().map_err(ImapError::from)?;
        said
    }
}

/// One [`Pull`] into the maildir leaf `leaf`, its state read from `state`, so a backfill and the
/// INBOX pull never share UID sets. The caller settles what it owes and writes the state. Only
/// bytes the session read are written.
pub(crate) fn pull_into<S: Reads + Heard + ?Sized>(
    session: &mut S,
    leaf: &Path,
    state: &Path,
    plan: &Pull,
) -> Result<Pulled, ImapError> {
    let folder = Folder::new(leaf);
    folder.ensure()?;
    let received = session.received().clone();
    pull(
        session,
        &folder.leaf(&received),
        read_sync_state(state)?,
        plan,
    )
}

/// A routine pull of one declared folder: read, push the `\Seen` flags it owes, keep the state.
fn sync_folder<S: Reads + Heard + MarksSeen + ?Sized>(
    session: &mut S,
    leaf: &Path,
    state: &Path,
    plan: &Pull,
) -> Result<Pulled, ImapError> {
    let pulled = pull_into(session, leaf, state, plan)?;
    write_sync_state(state, &settle(session, &pulled.owed, pulled.state.clone())?)?;
    Ok(pulled)
}

/// A Gmail account through lieer (`gmi sync` in its maildir), which reads lieer's own grant
/// and maps Gmail's labels to tags itself.
pub struct Lieer {
    pub program: PathBuf,
    /// The account's maildir, lieer's repository.
    pub maildir: PathBuf,
}

impl Puller for Lieer {
    fn pull(&self, _since: chrono::NaiveDate) -> Result<String, Unpulled> {
        said(
            &Cmd::new(&self.program)
                .arg("sync")
                .cwd(&self.maildir)
                .pass(suzatary_io_access::run::NETWORK),
        )
        .map(|output| tail(&output))
        .map_err(|failed| unpulled_by_lieer(&failed))
    }
}

/// A failed `gmi sync`: a sign-in the provider ended when the run's last `RefreshError` names a
/// [`Lapse`], else unclassified.
fn unpulled_by_lieer(failed: &str) -> Unpulled {
    Unpulled {
        class: Lapse::of_refresh_error(failed).map_or(Fault::Unclassified, |_| Fault::NeedsLogin),
        said: tail(failed),
    }
}

/// A Google account signed in from the box's card: lieer, handed an access token minted from
/// the box's grant (never the grant) before it syncs, its repository begun without lieer's own
/// sign-in where none is.
pub struct Google {
    pub lieer: Lieer,
    pub account: EmailAddress,
    pub grants: Grants,
}

impl Puller for Google {
    fn pull(&self, since: chrono::NaiveDate) -> Result<String, Unpulled> {
        let not_ready = |failed: NotReady| Unpulled {
            class: failed.class(),
            said: failed.to_string(),
        };
        let Lieer { program, maildir } = &self.lieer;
        self.grants
            .ready(&self.account, maildir)
            .map_err(not_ready)?;
        if !maildir.join(".gmailieer.json").exists() {
            said(
                &Cmd::new(program)
                    .args(["init", "--no-auth", self.account.as_str()])
                    .cwd(maildir)
                    .pass(suzatary_io_access::run::NETWORK),
            )
            .map_err(|failed| not_ready(NotReady::Failed(tail(&failed))))?;
        }
        self.lieer.pull(since)
    }
}

/// A Proton account through mbsync from the Bridge, pinned to the deployment's configuration
/// with `-c`, since which file it reads is a security property.
pub struct Mbsync {
    pub program: PathBuf,
    /// The deployment's `mbsyncrc`.
    pub config: PathBuf,
    pub channel: String,
}

impl Puller for Mbsync {
    fn pull(&self, _since: chrono::NaiveDate) -> Result<String, Unpulled> {
        // mbsync's `PassCmd` asks the secret store, so it is given what the store reads.
        ran(&Cmd::new(&self.program)
            .arg("-c")
            .arg(&self.config)
            .arg(&self.channel)
            .pass(suzatary_io_access::secrets::STORE))
    }
}

/// A syncing program's last line when it exited zero, or its failure's last line.
fn ran(cmd: &Cmd) -> Result<String, Unpulled> {
    said(cmd)
        .map(|output| tail(&output))
        .map_err(|failed| Unpulled {
            class: Fault::Unclassified,
            said: tail(&failed),
        })
}

#[cfg(test)]
mod tests {
    use suzatary_base::capability::{ImapToken, Secret};
    use suzatary_mail::mail::imap::maildir_name;
    use suzatary_plugin::imap::scripted::{Log, Mailbox, Scripted};

    use crate::dial::{Dialled, outlook};

    use super::*;

    /// What `gmi sync` prints when the provider refuses the refresh with `code`.
    fn refused(code: &str) -> String {
        format!(
            "Traceback (most recent call last):\n  File \"gmi\", line 1, in <module>\n\
             google.auth.exceptions.RefreshError: ('{code}: words', {{'error': '{code}', \
             'error_description': 'words'}})\n"
        )
    }

    /// A pull writes exactly the files `maildir_name` says, of bytes its session read.
    #[test]
    fn pull_writes_exactly_what_maildir_name_says_it_should() {
        let scratch = suzatary_testkit::scratch("pull-payoff");
        let root = scratch.path().join("leaf");
        let held = [b"one".to_vec(), b"two".to_vec(), b"three".to_vec()];
        let received = chrono::NaiveDate::from_ymd_opt(2026, 9, 2).expect("a date");
        let server = Scripted::new(
            Log::default(),
            vec![Mailbox::dated(
                INBOX,
                (1..)
                    .zip(&held)
                    .map(|(uid, raw)| (uid, received, raw.clone())),
            )],
        );
        let (endpoint, grant) = outlook().expect("the box's grant");
        let ada = suzatary_testkit::world::mail::account_email("ada");
        let connected = server.connected(&endpoint, &grant).expect("a read grant");
        let token = ImapToken::from_refresh(Secret::new("t"));
        let mut session = Dialled::new(connected, &ada, token)
            .session()
            .expect("a sign-in");

        let done = pull_into(
            &mut session,
            &root,
            &scratch.path().join("state.json"),
            &Pull::Window {
                folder: INBOX.to_owned(),
                since: chrono::NaiveDate::from_ymd_opt(2026, 9, 1).expect("a date"),
            },
        )
        .expect("a pull");
        assert_eq!(done.fetched, 3);

        let mut expected: Vec<String> = (1..)
            .zip(&held)
            .map(|(uid, raw)| maildir_name(raw, uid, true))
            .collect();
        expected.sort();
        let mut landed = Folder::new(&root)
            .file_names()
            .expect("lists what pull wrote");
        landed.sort();
        assert_eq!(landed, expected);
    }

    #[test]
    fn each_code_only_a_person_answers_is_a_sign_in() {
        for lapse in Lapse::ALL {
            let unpulled = unpulled_by_lieer(&refused(lapse.code()));
            assert_eq!(unpulled.class, Fault::NeedsLogin, "{lapse}");
            assert!(unpulled.said.contains(lapse.code()), "{}", unpulled.said);
        }
    }

    #[test]
    fn an_unknown_code_or_no_refresh_error_stays_unclassified() {
        for failed in [
            refused("temporarily_unavailable"),
            "gmi: could not resolve host".to_owned(),
            "invalid_grant mentioned outside a RefreshError".to_owned(),
        ] {
            assert_eq!(unpulled_by_lieer(&failed).class, Fault::Unclassified);
        }
    }
}
