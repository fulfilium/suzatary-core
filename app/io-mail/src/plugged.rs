//! An account a `mailbox` plugin reads (`sync = "plugin"`): the host runs its table's component
//! over the server the table's grant names, and the syncer lands what it answers through the
//! provenance law, keeping the plugin's cursor only when every message landed.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use suzatary_health::health::plugin::Refusal;
use suzatary_mail::mail::account::{ByPlugin, MailAccount};
use suzatary_mail::mail::fault::Fault;
use suzatary_mail::mail::puller::Unpulled;
use suzatary_os::present::Present as _;
use suzatary_plugin::imap::{Endpoint, Opens, Reach, Reading, Session, SessionError, Trust};
use suzatary_plugin::{Ask, Credential, Effects, MailSource, Pulled};
use suzatary_services::plugin::{self, Admitted, Grant, Places};

/// The mailbox plugins of an instance, by table name, as a sync runs them.
pub trait Mailboxes: Send + std::marker::Sync {
    /// The table `table`'s component, loaded as a `mailbox`, with what its run reaches.
    ///
    /// # Errors
    /// No such table, a bundle that does not match its pin, or a component the host refuses.
    fn load(&self, table: &str) -> Result<(MailSource, Effects), String>;
}

/// One account's pull, answered and not yet landed.
pub(crate) struct Plugged {
    pub(crate) pulled: Pulled,
    /// Where its cursor is kept once every message landed.
    pub(crate) cursor: PathBuf,
}

impl Plugged {
    /// Pull `account`, which `plugged` says a plugin reads, from the day `since`.
    pub(crate) fn pull(
        mailboxes: &dyn Mailboxes,
        state_dir: &Path,
        (account, plugged): (&MailAccount, &ByPlugin),
        since: chrono::NaiveDate,
    ) -> Result<Self, Unpulled> {
        let unpulled = |said: String| Unpulled {
            class: Fault::Unclassified,
            said: suzatary_plugin::land::tail(&said),
        };
        let (source, effects) = mailboxes.load(&plugged.plugin).map_err(unpulled)?;
        let cursor = cursor_file(state_dir, account, &plugged.plugin);
        let held = std::fs::read(&cursor)
            .present()
            .map_err(|failed| unpulled(format!("its cursor could not be read: {failed}")))?;
        let opens = Arc::new(Servers {
            user: account.email.to_string(),
        });
        let run = source.pull(&effects, opens, &Ask::Routine(since), held.as_deref());
        for said in &run.said {
            eprintln!("plugin {} said: {said}", plugged.plugin);
        }
        Ok(Self {
            pulled: run.result.map_err(|failed| unpulled(failed.to_string()))?,
            cursor,
        })
    }
}

/// Where the cursor of `table`'s reading of `account` is kept: by both, so an account moved to
/// another table starts that table's reading afresh.
fn cursor_file(state_dir: &Path, account: &MailAccount, table: &str) -> PathBuf {
    state_dir.join(format!("{}.{table}.cursor", account.slug()))
}

/// Keep the cursor a landed pull answered.
pub(crate) fn keep_cursor(path: &Path, cursor: &[u8]) -> Result<(), String> {
    suzatary_os::durable::replace(path, cursor, suzatary_os::durable::Mode::Private)
        .map_err(|failed| format!("its cursor was not kept: {failed}"))
}

/// The deployment's way to a mailbox plugin's server: the one its grant names, reached over the
/// public internet and checked against the web's roots, signed in as the account's address. A
/// server on this box is refused by the reach until a bundle can declare its certificate.
struct Servers {
    user: String,
}

impl Opens for Servers {
    fn open(
        &self,
        grant: &Grant,
        credential: &dyn Fn(&Admitted<plugin::Reads>) -> Result<Credential, Refusal>,
    ) -> Result<Box<dyn Reading>, SessionError> {
        let Places::Server(server) = grant.places() else {
            return Err(SessionError::Name {
                host: grant.name().to_string(),
                why: "the grant names no mail server".to_owned(),
            });
        };
        let endpoint = Endpoint::new(server.host(), server.port(), Reach::Public, Trust::Roots)?;
        let session = Session::sign_in(endpoint.connect(grant)?, &self.user, credential)?;
        Ok(Box::new(session))
    }
}
