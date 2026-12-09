//! The three pullers, one per account kind: mbsync from the Proton Bridge, and lieer from Gmail on
//! its own grant or on the box's Google grant.

use std::path::PathBuf;

use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::fault::Fault;
use suzatary_mail::mail::oauth::Lapse;
use suzatary_mail::mail::puller::{Puller, Unpulled};

use crate::google::{Grants, NotReady};
use crate::sync::{said, tail};
use suzatary_io_access::run::Cmd;

/// Looked up on `PATH`, as is [`MBSYNC`].
pub const LIEER: &str = "gmi";
pub const MBSYNC: &str = "mbsync";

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
    use super::*;

    /// What `gmi sync` prints when the provider refuses the refresh with `code`.
    fn refused(code: &str) -> String {
        format!(
            "Traceback (most recent call last):\n  File \"gmi\", line 1, in <module>\n\
             google.auth.exceptions.RefreshError: ('{code}: words', {{'error': '{code}', \
             'error_description': 'words'}})\n"
        )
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
