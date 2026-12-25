//! An account a `mailbox` plugin reads (`sync = "plugin"`): the host runs its table's component
//! over the server the table's grant names, and the syncer lands what it answers through the
//! provenance law, keeping the plugin's cursor only when every message landed.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use suzatary_health::health::plugin::Refusal;
use suzatary_mail::mail::account::{ByPlugin, MailAccount};
use suzatary_mail::mail::fault::Fault;
use suzatary_mail::mail::imap::INBOX;
use suzatary_mail::mail::slot::Slot;
use suzatary_os::present::Present as _;
use suzatary_plugin::imap::{
    Endpoint, Fence, Fenced, Opens, Reach, Reading, Session, SessionError, Trust,
};
use suzatary_plugin::{Ask, Credential, Effects, MailSource, Pulled, RunError};
use suzatary_services::plugin::{self, Admitted, Grant, Places};

use crate::tables::{SIGN_IN_WITHIN, Tables};

/// The mailbox plugins of an instance, by table name, as a sync runs them.
pub trait Mailboxes: Send + std::marker::Sync {
    /// The table `table`'s component, loaded as a `mailbox`, with what its run reaches.
    ///
    /// # Errors
    /// No such table, a bundle that does not match its pin, or a component the host refuses.
    fn load(&self, table: &str) -> Result<(MailSource, Effects), String>;

    /// The way to the server each grant names, signed in as `user`.
    fn servers(&self, user: String) -> Box<dyn Opens> {
        Box::new(Servers { user })
    }
}

/// An instance with no mailbox plugin, for a test whose roster has no plugin account.
#[cfg(test)]
pub(crate) struct NoPlugin;

#[cfg(test)]
impl Mailboxes for NoPlugin {
    fn load(&self, table: &str) -> Result<(MailSource, Effects), String> {
        Err(format!("no plugin {table}"))
    }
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
        let cursor = cursor_file(state_dir, account, &plugged.plugin);
        let held = std::fs::read(&cursor)
            .present()
            .map_err(|failed| format!("its cursor could not be read: {failed}"))?;
        let pulled = ask(
            mailboxes,
            (account, plugged),
            &Ask::Routine(since),
            held.as_deref(),
        )?;
        Ok(Self { pulled, cursor })
    }
}

/// Why an account's pull failed: its class where the box saw the cause, and the words of its
/// report.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{why}")]
pub struct Unpulled {
    pub fault: Fault,
    pub why: String,
}

/// A failure the box has only words for.
impl From<String> for Unpulled {
    fn from(why: String) -> Self {
        Self {
            fault: Fault::Unclassified,
            why,
        }
    }
}

/// Run `account`'s table, which `plugged` names, on `ask` from `cursor`.
///
/// # Errors
/// The table could not be loaded, or the run failed, in the host's words.
pub fn ask(
    mailboxes: &dyn Mailboxes,
    (account, plugged): (&MailAccount, &ByPlugin),
    ask: &Ask,
    cursor: Option<&[u8]>,
) -> Result<Pulled, Unpulled> {
    let (source, effects) = mailboxes.load(&plugged.plugin)?;
    let servers = mailboxes.servers(account.email.to_string());
    let fence = Fence::of(ask, account);
    let run = source.pull(&effects, Arc::new(Fenced::new(servers, fence)), ask, cursor);
    for said in &run.said {
        eprintln!("plugin {} said: {said}", plugged.plugin);
    }
    run.result.map_err(|failed| Unpulled {
        fault: match &failed {
            RunError::SignIn(refusal) => Fault::from(refusal),
            // The plugin's own words say nothing of a request the host would not send.
            RunError::Plugin(_)
            | RunError::Instantiate(_)
            | RunError::Deadline
            | RunError::Memory
            | RunError::Trapped(_) => (run.fetches.iter())
                .filter_map(|fetch| fetch.outcome.as_ref().err())
                .map(Fault::from)
                .find(|fault| *fault != Fault::Unclassified)
                .unwrap_or(Fault::Unclassified),
        },
        why: failed.to_string(),
    })
}

/// What `mail idle` waits on for `account`: a session on the server of the grant of `plugged`'s
/// table that takes the `imap` slot, signed in as the account, with INBOX examined. No plugin
/// runs.
///
/// # Errors
/// The table declares no such grant, or the session could not be opened.
pub fn watch(
    tables: &Tables,
    account: &MailAccount,
    plugged: &ByPlugin,
) -> Result<Box<dyn Reading>, String> {
    let grant = tables
        .grant(plugged, Slot::Imap)
        .ok_or_else(|| format!("the plugin {} declares no imap grant", plugged.plugin))?;
    let servers = Servers {
        user: account.email.to_string(),
    };
    let signed_in = |admitted: &Admitted<plugin::Reads>| {
        suzatary_plugin::credential(admitted, tables.effects(), SIGN_IN_WITHIN)
    };
    let mut session = (servers.open(grant, &signed_in)).map_err(|failed| failed.to_string())?;
    session
        .examine(INBOX)
        .map_err(|failed| failed.to_string())?;
    Ok(session)
}

/// Where the cursor of `table`'s reading of `account` is kept: by both, so an account moved to
/// another table starts that table's reading afresh.
pub(crate) fn cursor_file(state_dir: &Path, account: &MailAccount, table: &str) -> PathBuf {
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
