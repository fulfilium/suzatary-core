//! The mailbox a tape stands in for: one account's folders on a scripted IMAP server, signed in
//! with the grant the run is given.

use std::num::NonZeroU32;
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
    uidvalidity: NonZeroU32,
    messages: Vec<Message>,
}

/// A message as the server holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Message {
    uid: u32,
    received: NaiveDate,
    raw: String,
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
    /// The generation its UIDs are relative to; 1 when the tape says nothing.
    #[serde(default = "first_generation")]
    uidvalidity: NonZeroU32,
    #[serde(default)]
    messages: Vec<RawMessage>,
}

fn first_generation() -> NonZeroU32 {
    NonZeroU32::MIN
}

/// A message as a tape spells it: its bytes alone, or its bytes with the UID and the day the
/// server gave it. A UID the tape leaves out is the one after the folder's last, and a day it
/// leaves out is the day the tape's `at` writes.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RawMessage {
    Plain(String),
    Held(RawHeld),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawHeld {
    raw: String,
    uid: Option<u32>,
    /// The day the server received it, `YYYY-MM-DD`.
    date: Option<String>,
}

impl RawMessage {
    fn held(self) -> RawHeld {
        match self {
            RawMessage::Plain(raw) => RawHeld {
                raw,
                uid: None,
                date: None,
            },
            RawMessage::Held(held) => held,
        }
    }
}

/// What a step does to the mailbox before its run: a folder the server renumbers, and mail that
/// arrives.
#[derive(Debug)]
pub(crate) struct RawChanges {
    /// Folders the server replaces under a new UIDVALIDITY, each by its name.
    pub(crate) folders: Vec<RawReplaced>,
    pub(crate) arrivals: Vec<RawArrival>,
}

impl RawChanges {
    pub(crate) fn is_empty(&self) -> bool {
        self.folders.is_empty() && self.arrivals.is_empty()
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawReplaced {
    name: String,
    uidvalidity: NonZeroU32,
    #[serde(default)]
    messages: Vec<RawMessage>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawArrival {
    folder: String,
    raw: String,
    uid: Option<u32>,
    date: Option<String>,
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
    #[error("message {message} of folder {folder} {fault}")]
    Message {
        folder: usize,
        message: usize,
        fault: Fault,
    },
    /// An entry of a step's `folders` that names no folder of the mailbox.
    #[error("folders entry {0} names no folder of the mailbox")]
    Replaced(usize),
    /// An entry of a step's `arrivals` that names no folder of the mailbox.
    #[error("arrivals entry {0} names no folder of the mailbox")]
    Arrived(usize),
    /// An entry of a step's `arrivals` whose message is refused.
    #[error("arrivals entry {entry} {fault}")]
    Arrival { entry: usize, fault: Fault },
}

/// What is wrong with one message of a tape.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    #[error("is not plain text")]
    Binary,
    #[error("has a UID that is zero or no higher than the one before it")]
    Uid,
    #[error("has a date that is not a day, as YYYY-MM-DD")]
    Day,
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

/// One message of a tape, read at the edge: a UID above `last`, and the day it was received.
fn message(raw: RawMessage, last: u32, today: NaiveDate) -> Result<Message, Fault> {
    let raw = raw.held();
    if !plain(&raw.raw) {
        return Err(Fault::Binary);
    }
    let uid = raw
        .uid
        .or(last.checked_add(1))
        .filter(|uid| *uid > last)
        .ok_or(Fault::Uid)?;
    let received = match raw.date {
        Some(text) => NaiveDate::parse_from_str(&text, "%Y-%m-%d").map_err(|_| Fault::Day)?,
        None => today,
    };
    Ok(Message {
        uid,
        received,
        raw: raw.raw,
    })
}

/// A folder's messages, each above the UID of the one before it; the place of the first refused.
fn messages(raws: Vec<RawMessage>, today: NaiveDate) -> Result<Vec<Message>, (usize, Fault)> {
    let mut kept: Vec<Message> = Vec::new();
    for (place, raw) in raws.into_iter().enumerate() {
        let last = kept.last().map_or(0, |held| held.uid);
        kept.push(message(raw, last, today).map_err(|fault| (place + 1, fault))?);
    }
    Ok(kept)
}

impl RawAccount {
    /// `today` is the day a message the tape leaves undated was received: the day its `at` writes.
    pub(crate) fn parse(self, today: NaiveDate) -> Result<Account, AccountError> {
        let mut folders = Vec::new();
        for (folder, raw) in self.folders.into_iter().enumerate() {
            let messages = messages(raw.messages, today).map_err(|(message, fault)| {
                AccountError::Message {
                    folder: folder + 1,
                    message,
                    fault,
                }
            })?;
            folders.push(Held {
                name: raw.name,
                role: match raw.role {
                    RawRole::Inbox => Role::Inbox,
                    RawRole::Kept => Role::Kept,
                },
                attributes: raw.attributes,
                uidvalidity: raw.uidvalidity,
                messages,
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

    /// The mailbox after `changes`: the folders it replaces, then the mail that arrives.
    pub(crate) fn amended(
        &self,
        changes: RawChanges,
        today: NaiveDate,
    ) -> Result<Self, AccountError> {
        let mut next = self.clone();
        for (place, replaced) in changes.folders.into_iter().enumerate() {
            let place = place + 1;
            let held = (next.folders.iter_mut())
                .find(|held| held.name == replaced.name)
                .ok_or(AccountError::Replaced(place))?;
            held.uidvalidity = replaced.uidvalidity;
            held.messages = messages(replaced.messages, today).map_err(|(message, fault)| {
                AccountError::Message {
                    folder: place,
                    message,
                    fault,
                }
            })?;
        }
        for (entry, arrival) in changes.arrivals.into_iter().enumerate() {
            let entry = entry + 1;
            let held = (next.folders.iter_mut())
                .find(|held| held.name == arrival.folder)
                .ok_or(AccountError::Arrived(entry))?;
            let last = held.messages.last().map_or(0, |held| held.uid);
            let sent = RawHeld {
                raw: arrival.raw,
                uid: arrival.uid,
                date: arrival.date,
            };
            let arrived = message(RawMessage::Held(sent), last, today)
                .map_err(|fault| AccountError::Arrival { entry, fault })?;
            held.messages.push(arrived);
        }
        Ok(next)
    }

    fn served(&self) -> Vec<Folder> {
        self.folders
            .iter()
            .map(|held| {
                let folder = Folder::dated(
                    &held.name,
                    held.messages
                        .iter()
                        .map(|held| (held.uid, held.received, held.raw.clone().into_bytes())),
                )
                .validity(held.uidvalidity.get());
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

#[cfg(test)]
mod tests {
    use super::*;

    fn day(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, day).expect("a day")
    }

    fn account(folders: &str) -> Result<Account, AccountError> {
        let text = format!("user = \"ada@example.test\"\nask = \"junk\"\n{folders}");
        toml::from_str::<RawAccount>(&text)
            .expect("a mailbox table")
            .parse(day(30))
    }

    fn changes(text: &str) -> RawChanges {
        #[derive(Deserialize)]
        struct Step {
            #[serde(default)]
            folders: Vec<RawReplaced>,
            #[serde(default)]
            arrivals: Vec<RawArrival>,
        }
        let step: Step = toml::from_str(text).expect("a step's tables");
        RawChanges {
            folders: step.folders,
            arrivals: step.arrivals,
        }
    }

    const FOLDER: &str = r#"
        [[folders]]
        name = "INBOX"
        role = "inbox"
        uidvalidity = 7
        messages = [
          { raw = "Subject: one\n\nhello\n", date = "2026-11-24" },
          { raw = "Subject: two\n\nhello\n", uid = 4 },
          { raw = "Subject: three\n\nhello\n" },
        ]
    "#;

    /// A message the tape leaves without a UID follows the one before it, and one it leaves
    /// without a day is received when the tape is replayed.
    #[test]
    fn a_message_is_numbered_after_the_one_before_it_and_dated_when_replayed() {
        let held = account(FOLDER).expect("a mailbox");
        let seen: Vec<_> = held.folders[0]
            .messages
            .iter()
            .map(|message| (message.uid, message.received))
            .collect();
        assert_eq!(seen, [(1, day(24)), (4, day(30)), (5, day(30))]);
    }

    /// A step replaces a folder under a new UIDVALIDITY or adds mail to it, and refuses a folder
    /// the mailbox does not hold, a UID that does not climb and a message that is not text.
    #[test]
    fn a_step_replaces_a_folder_and_adds_mail_to_it() {
        let held = account(FOLDER).expect("a mailbox");
        let amended = held
            .amended(
                changes(
                    r#"
                    [[folders]]
                    name = "INBOX"
                    uidvalidity = 8
                    messages = [{ raw = "Subject: fresh\n\nhello\n" }]
                    [[arrivals]]
                    folder = "INBOX"
                    raw = "Subject: later\n\nhello\n"
                    date = "2026-12-01"
                "#,
                ),
                day(30),
            )
            .expect("an amended mailbox");
        let inbox = &amended.folders[0];
        assert_eq!(inbox.uidvalidity.get(), 8);
        assert_eq!(
            inbox.messages.iter().map(|m| m.uid).collect::<Vec<_>>(),
            [1, 2]
        );
        assert_eq!(
            held.folders[0].uidvalidity.get(),
            7,
            "the mailbox before is as it was"
        );
        for (tables, refused) in [
            (
                "[[arrivals]]\nfolder = \"INBOX\"\nraw = \"x\"\nuid = 5\n",
                AccountError::Arrival {
                    entry: 1,
                    fault: Fault::Uid,
                },
            ),
            (
                "[[arrivals]]\nfolder = \"INBOX\"\nraw = \"x\"\ndate = \"soon\"\n",
                AccountError::Arrival {
                    entry: 1,
                    fault: Fault::Day,
                },
            ),
            (
                "[[arrivals]]\nfolder = \"INBOX\"\nraw = \"x\\u0000\"\n",
                AccountError::Arrival {
                    entry: 1,
                    fault: Fault::Binary,
                },
            ),
            (
                "[[folders]]\nname = \"INBOX\"\nuidvalidity = 2\nmessages = [{ raw = \"x\", uid = 0 }]\n",
                AccountError::Message {
                    folder: 1,
                    message: 1,
                    fault: Fault::Uid,
                },
            ),
        ] {
            assert_eq!(
                held.amended(changes(tables), day(30)).err(),
                Some(refused),
                "{tables}"
            );
        }
    }
}
