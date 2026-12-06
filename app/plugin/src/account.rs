//! The mailbox a tape stands in for: one account's folders on a scripted IMAP server, signed in
//! with the grant the run is given.

use std::path::Path;

use chrono::NaiveDate;
use serde::Deserialize;
use suzatary_health::health::plugin::Refusal;
use suzatary_mail::mail::imap::{Key, Quoted};
use suzatary_services::plugin::{Admitted, Grant, Places, Reads};

use crate::Ask;
use crate::Credential;
use crate::imap::scripted::{Log, Mailbox as Folder, Scripted};
use crate::imap::{Endpoint, Opens, Reach, Reading, Session, SessionError, Trust};
use crate::land::{Mailbox as Landing, Role};
use crate::tape::plain;

/// A tape's `[mailbox]`, parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    user: String,
    ask: Ask,
    folders: Vec<Held>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Held {
    name: String,
    role: Role,
    attributes: Option<String>,
    messages: Vec<String>,
}

/// The table as the file spells it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawAccount {
    user: String,
    ask: RawAsk,
    #[serde(default)]
    folders: Vec<RawFolder>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFolder {
    name: String,
    role: RawRole,
    attributes: Option<String>,
    #[serde(default)]
    messages: Vec<String>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum RawRole {
    Inbox,
    Kept,
}

/// What a mailbox is asked, as a tape spells it: `"junk"`, `{ routine = "2026-11-30" }` or
/// `{ older = [{ since = "2026-01-01" }, { from = "ada" }] }`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum RawAsk {
    Routine(String),
    Older(Vec<RawKey>),
    Junk,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum RawKey {
    Since(String),
    Before(String),
    From(String),
    To(String),
    Subject(String),
    Body(String),
}

/// Why a mailbox's table was refused, in words that hold no message text.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AccountError {
    #[error("{0:?} is not a day, as YYYY-MM-DD")]
    Day(String),
    #[error("a search text may hold only printable ASCII, no quote and no backslash")]
    Text,
    #[error("message {message} of folder {folder} is not plain text")]
    Binary { folder: usize, message: usize },
}

impl RawAsk {
    pub(crate) fn parse(self) -> Result<Ask, AccountError> {
        let day = |text: String| {
            NaiveDate::parse_from_str(&text, "%Y-%m-%d").map_err(|_| AccountError::Day(text))
        };
        let quoted = |text: String| Quoted::new(&text).ok_or(AccountError::Text);
        Ok(match self {
            RawAsk::Routine(since) => Ask::Routine(day(since)?),
            RawAsk::Junk => Ask::Junk,
            RawAsk::Older(keys) => Ask::Older(
                keys.into_iter()
                    .map(|key| match key {
                        RawKey::Since(text) => day(text).map(Key::Since),
                        RawKey::Before(text) => day(text).map(Key::Before),
                        RawKey::From(text) => quoted(text).map(Key::From),
                        RawKey::To(text) => quoted(text).map(Key::To),
                        RawKey::Subject(text) => quoted(text).map(Key::Subject),
                        RawKey::Body(text) => quoted(text).map(Key::Body),
                    })
                    .collect::<Result<_, _>>()?,
            ),
        })
    }
}

impl RawAccount {
    pub(crate) fn parse(self) -> Result<Account, AccountError> {
        let mut folders = Vec::new();
        for (folder, raw) in self.folders.into_iter().enumerate() {
            if let Some(message) = raw.messages.iter().position(|text| !plain(text)) {
                return Err(AccountError::Binary {
                    folder: folder + 1,
                    message: message + 1,
                });
            }
            folders.push(Held {
                name: raw.name,
                role: match raw.role {
                    RawRole::Inbox => Role::Inbox,
                    RawRole::Kept => Role::Kept,
                },
                attributes: raw.attributes,
                messages: raw.messages,
            });
        }
        Ok(Account {
            user: self.user,
            ask: self.ask.parse()?,
            folders,
        })
    }
}

impl Account {
    /// What a call is asked unless its step names another.
    #[must_use]
    pub fn ask(&self) -> &Ask {
        &self.ask
    }

    /// The account as the lander declares it: each folder a leaf. Nothing is written under the
    /// empty root, since a trial only asks the provenance law.
    pub(crate) fn landing(&self) -> Landing {
        let leaves = self.folders.iter().map(|f| (f.name.clone(), f.role));
        Landing::new(Path::new(""), self.user.clone(), "tape", leaves.collect())
    }

    fn served(&self) -> Vec<Folder> {
        self.folders
            .iter()
            .map(|held| {
                let folder = Folder::numbered(
                    &held.name,
                    held.messages.iter().map(|text| text.clone().into_bytes()),
                );
                match &held.attributes {
                    Some(attributes) => folder.marked(attributes),
                    None => folder,
                }
            })
            .collect()
    }
}

/// The server behind every grant a call opens. A grant that names no server is refused where the
/// real endpoint would refuse it, by the grant's own places.
impl Opens for Account {
    fn open(
        &self,
        grant: &Grant,
        credential: &dyn Fn(&Admitted<Reads>) -> Result<Credential, Refusal>,
    ) -> Result<Box<dyn Reading>, SessionError> {
        let (host, port) = match grant.places() {
            Places::Server(server) => (server.host(), server.port()),
            Places::Paths { .. } => ("imap.invalid", 993),
        };
        let endpoint = Endpoint::new(host, port, Reach::Public, Trust::Roots)?;
        let connected = Scripted::new(Log::default(), self.served()).connected(&endpoint, grant)?;
        let session = Session::sign_in(connected, &self.user, credential)?;
        Ok(Box::new(session))
    }
}
