//! An act the box performs itself when the owner taps its proposal.
//!
//! A consent names its slot and has no `scope` field on purpose: each slot is a grant of its own in
//! its plugin's table, so a leaked read token still cannot send.

use prodrome_data::literal::{ProdromeError, Value};
use serde::{Deserialize, Serialize};
use suzatary_base::drive_path::DrivePath;
use suzatary_signatures::signatures::Enrolment;

use prodrome_data::literal::codec::{Constructor, Fields, Literal, arm, no_arm, record};
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::reference::ProposalRef;
use suzatary_connect::connect::Connection;
use suzatary_connect::settings::Help;
use suzatary_google::calendar::{NewEvent, Provider};
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::slot::Slot;
use suzatary_memory::secretary::locked_text;
use suzatary_memory::secretary::memory;
use suzatary_services::plugin::Release;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Act {
    /// No `value` field on purpose: the value travels only in the tap's body, never stored.
    Secret {
        /// The secret's name as declared when asked; the tap mints it against the names
        /// declared then, so a card cannot outlive its declaration.
        name: String,
        why: String,
    },
    /// Read the web once: a request no allow rule covers, sent only on a tap.
    Web {
        request: suzatary_services::web::WebRequest,
        /// The rule the secretary drafted for "Always allow", if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rule: Option<suzatary_services::web::AllowRule>,
    },
    /// Propose this diff against this commit as a pull request; a person merges it.
    Patch {
        repo: suzatary_base::repo_ids::RepoName,
        /// Who can read the branch once pushed, as the listing said when proposed.
        visibility: suzatary_services::repos::Visibility,
        base: suzatary_base::repo_ids::CommitId,
        patch: suzatary_services::repos::Patch,
        message: String,
    },
    /// Read one of the owner's documents in a folder no `drive_allow` entry covers, redacted.
    #[serde(rename = "drive_read")]
    DriveRead {
        path: DrivePath,
        /// Its size in bytes as listed when asked, for the card.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        size: Option<u64>,
    },
    /// Start a cloud coding session with this task; it spends the owner's usage, so only he acts.
    #[serde(rename = "coding_session")]
    CodingSession {
        /// What the session is asked to do, as the fire sends it.
        task: crate::coding::Task,
    },
    /// Trust a new device's key (SPEC law 42), on a tap a trusted device endorses.
    Device(Enrolment),
    /// Sign the model in: the tap runs the sign-in on the box, which files the code's card.
    #[serde(rename = "sign_in")]
    SignIn {
        /// The episode in the box's words, when a model last answered; `None` before any has.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        since: Option<String>,
    },
    /// No `code` field on purpose: the code travels only in the tap's body, and its token only
    /// into the secret store.
    #[serde(rename = "sign_in_code")]
    SignInCode {
        url: crate::secretary::sign_in::SignInUrl,
    },
    /// Ask the secret store again, which could not answer for a declared name; the passphrase is
    /// typed at the box.
    #[serde(rename = "unlock_store")]
    UnlockStore {
        /// Where the last unlock card not answered no was asked, so a store that answers and
        /// locks again is a new card.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        after: Option<ProposalRef>,
    },
    /// Write a connection's table into the instance file.
    Connect { connection: Connection },
    /// Take a connection's table out; a mail account's mail goes only on the card's wider yes.
    Disconnect { connection: Connection },
    /// Let a plugin reach one more origin, naming the origin and never the link.
    Grant {
        plugin: suzatary_health::health::plugin::PluginName,
        origin: suzatary_health::health::plugin::Origin,
    },
    /// Keep the box's Google Cloud client: the tap's value is its downloaded file, which travels
    /// only in the tap's body and is kept only when it lists `redirect`.
    #[serde(rename = "google_client")]
    GoogleClient {
        /// The box's callback, as the client must list it.
        redirect: suzatary_google::google::RedirectUri,
    },
    /// Sign a Google account in with Google, bound to the tapping owner.
    #[serde(rename = "google_sign_in")]
    GoogleSignIn {
        account: EmailAddress,
        scopes: suzatary_google::google::Scopes,
    },
    /// Sign an account in to the authorization-code grant its table declares, bound to the
    /// tapping owner. The grant is named as the table declares it, and the tap looks it up
    /// there, so a card cannot outlive its table.
    #[serde(rename = "auth_code")]
    AuthCode {
        grant: String,
        account: EmailAddress,
    },
    /// Write one event into the account's own calendar at `provider`, as the card shows it.
    #[serde(rename = "calendar_event")]
    CalendarEvent {
        account: EmailAddress,
        /// Whose calendar of the account: an address may keep calendars at both. An act stored
        /// before the field existed is a Google one, and prints back as it was.
        #[serde(
            default = "Provider::google",
            skip_serializing_if = "Provider::is_google"
        )]
        provider: Provider,
        event: NewEvent,
    },
    /// Erase these words, which may restate a forgotten fact its erasure left in other words.
    Erase {
        fact: memory::FactId,
        keys: std::collections::BTreeSet<locked_text::KeyName>,
    },
    /// Retract the summary `node` shows, as the memory page's Wrong does.
    Retract {
        #[serde(with = "node_text")]
        node: prodrome_data::event::Hash,
    },
    /// Ask the owner's request again in a fresh topic, copying turn `turn` only while it is his
    /// own clean words (`suzatary_cards::secretary::afresh::Request::at_tap`).
    Afresh {
        conversation: ConversationId,
        /// The request's index among that conversation's turns.
        turn: usize,
    },
    /// Leave every later message from `sender` out of the triage queue, as asked on `message`.
    Noise {
        /// The address, as the queue lists the message's sender.
        sender: String,
        /// The queued message the sender was read off, by its canonical hash.
        message: String,
    },
    /// Apply the changes of the triage card `card` the secretary withdrew.
    Restore {
        card: suzatary_base::reference::ProposalRef,
    },
    /// Authorise a Microsoft account for one slot's grant of its plugin table, by the device-code
    /// flow.
    /// A slot is a grant of its own: reading, sending and calendars never share a token.
    #[serde(untagged)]
    Consent {
        #[serde(rename = "kind")]
        slot: Slot,
        /// The account to authorise.
        account: EmailAddress,
    },
}

impl Act {
    /// Its kind, one stable token a verb's answer names it by.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Act::Consent { slot, .. } => slot.kind(),
            Act::Secret { .. } => "secret",
            Act::Web { .. } => "web",
            Act::Patch { .. } => "patch",
            Act::DriveRead { .. } => "drive_read",
            Act::CodingSession { .. } => "coding_session",
            Act::Device(_) => "device",
            Act::SignIn { .. } => "sign_in",
            Act::SignInCode { .. } => "sign_in_code",
            Act::UnlockStore { .. } => "unlock_store",
            Act::Connect { .. } => "connect",
            Act::Disconnect { .. } => "disconnect",
            Act::Grant { .. } => "grant",
            Act::GoogleClient { .. } => "google_client",
            Act::GoogleSignIn { .. } => "google_sign_in",
            Act::AuthCode { .. } => "auth_code",
            Act::CalendarEvent { .. } => "calendar_event",
            Act::Erase { .. } => "erase",
            Act::Afresh { .. } => "afresh",
            Act::Retract { .. } => "retract",
            Act::Noise { .. } => "noise",
            Act::Restore { .. } => "restore",
        }
    }

    /// The imperative a card and a turn both print, written once so the two cannot drift; a
    /// bundle's words are `release`'s.
    #[must_use]
    pub fn sentence(&self, release: &Release) -> String {
        match self {
            Act::Consent { slot, account } => slot.sentence(account),
            Act::Secret { name, why } => {
                format!("store {} ({why})", Help::label(name, release))
            }
            Act::Web { request, .. } => request.sentence(),
            Act::Patch {
                repo,
                patch,
                message,
                ..
            } => {
                let files = patch.files().len();
                format!(
                    "open a pull request on {repo} ({files} file{}): {}",
                    suzatary_base::spelling::plural(files, "", "s"),
                    message.lines().next().unwrap_or_default()
                )
            }
            Act::DriveRead { path, .. } => format!(
                "read the text of {} in {}",
                path.name().unwrap_or("/"),
                folder_of(path)
            ),
            Act::CodingSession { task } => {
                format!("start a coding session: {}", task.headline())
            }
            Act::Device(enrolment) => format!(
                "trust the device key {}… to write as {}",
                suzatary_base::spelling::shorten(enrolment.key.as_str(), 12).to_owned(),
                enrolment.actor
            ),
            Act::SignIn { .. } => {
                "connect a model: sign it in, which runs its sign-in on the box and shows you \
                 its link"
                    .to_owned()
            }
            Act::SignInCode { .. } => {
                "finish the sign-in with the code its page shows; the token it is exchanged for \
                 is kept as the model's sign-in"
                    .to_owned()
            }
            Act::UnlockStore { after } => {
                let unlock = "unlock the secret store on the box, then tap to have it asked again; \
                              until it answers, no card for a secret it holds is filed or withdrawn";
                match after {
                    None => unlock.to_owned(),
                    Some(card) => format!("{unlock} (it is locked again after {card})"),
                }
            }
            Act::Connect { connection } => connecting(&connection.worded(release)),
            Act::Disconnect { connection } => {
                let connection = connection.worded(release);
                format!(
                    "remove {}: {} goes from the instance file, and its todos, cards and \
                     conversations stay",
                    connection.called(),
                    connection.writes()
                )
            }
            Act::Grant { plugin, origin } => format!(
                "let {} reach {origin}",
                suzatary_connect::connect::plugin_called(plugin.as_str(), release)
            ),
            Act::GoogleClient { redirect } => format!(
                "keep the box's Google Cloud client, a web application client listing {redirect} \
                 as its redirect URI; every Google account signs in through it"
            ),
            Act::GoogleSignIn { account, scopes } => format!(
                "sign {account} in with Google, granting {}: the box opens Google's consent page, \
                 and Google sends you back here",
                scopes.sentence()
            ),
            Act::AuthCode { account, .. } => format!(
                "sign {account} in to its provider: the box opens the provider's consent page, \
                 and the provider sends you back here"
            ),
            Act::CalendarEvent {
                account,
                provider,
                event,
            } => event_in(account, *provider, event),
            Act::Erase { fact, keys } => format!(
                "erase {} more passage{} of this conversation around fact {fact}, now forgotten: \
                 the turn that said it and the answers of its round, which may say it in other \
                 words",
                keys.len(),
                suzatary_base::spelling::plural(keys.len(), "", "s")
            ),
            Act::Retract { node } => retracting(node),
            Act::Afresh { .. } => "start it in a fresh conversation: a new topic that holds only \
                                   your request, word for word, and nothing this one read"
                .to_owned(),
            Act::Noise { sender, message } => silencing(sender, message),
            Act::Restore { card } => format!("Apply the changes of {card} after all"),
        }
    }
}

fn connecting(connection: &Connection) -> String {
    format!(
        "connect {}: the box writes {} into the instance file, then asks for each step it \
         needs{}",
        connection.called(),
        connection.writes(),
        if *connection.id() == suzatary_connect::connect::TemplateId::Google {
            "; an address lieer reads already keeps its entry, read by lieer, until its sign-in \
             with Google is kept and has read its mail"
        } else {
            ""
        }
    )
}

fn silencing(sender: &str, message: &str) -> String {
    format!(
        "leave every later message from {sender} out of triage, as the triage agent asked on \
         mail:{}",
        suzatary_base::spelling::shorten(message, 12).to_owned()
    )
}

fn retracting(node: &prodrome_data::event::Hash) -> String {
    format!(
        "mark wrong the summary {}… on the Memory page: it is deleted, never shown to a model \
         again, and written again from your lines, with every summary above it",
        suzatary_base::spelling::shorten(&node.to_hex(), 12).to_owned()
    )
}

/// The folder a document is in: the one "Always allow this folder" names.
#[must_use]
pub fn folder_of(path: &DrivePath) -> DrivePath {
    path.parent().unwrap_or_else(DrivePath::root)
}

pub const SECRET: Constructor = ("Secret", &["name", "why"]);
pub const WEB: Constructor = ("Web", &["request", "rule"]);
pub const PATCH: Constructor = ("Patch", &["repo", "visibility", "base", "patch", "message"]);
pub const DRIVE_READ: Constructor = ("DriveRead", &["path", "size"]);
pub const CODING_SESSION: Constructor = ("CodingSession", &["task"]);
pub const DEVICE: Constructor = ("Device", &["actor", "key"]);
pub const SIGN_IN: Constructor = ("SignIn", &["since"]);
pub const SIGN_IN_CODE: Constructor = ("SignInCode", &["url"]);
pub const UNLOCK_STORE: Constructor = ("UnlockStore", &["after"]);
pub const CONNECT: Constructor = ("Connect", &["connection"]);
pub const DISCONNECT: Constructor = ("Disconnect", &["connection"]);
pub const GRANT: Constructor = ("Grant", &["plugin", "origin"]);
pub const ERASE: Constructor = ("Erase", &["fact", "keys"]);
pub const AFRESH: Constructor = ("Afresh", &["conversation", "turn"]);
pub const RETRACT: Constructor = ("Retract", &["node"]);
pub const NOISE: Constructor = ("Noise", &["sender", "message"]);
pub const RESTORE: Constructor = ("Restore", &["card"]);
pub const GOOGLE_CLIENT: Constructor = ("GoogleClient", &["redirect"]);
pub const GOOGLE_SIGN_IN: Constructor = ("GoogleSignIn", &["account", "scopes"]);
pub const AUTH_CODE: Constructor = ("AuthCode", &["grant", "account"]);
pub const CALENDAR_EVENT: Constructor = ("CalendarEvent", &["account", "title", "when", "place"]);
/// A Google event that invites people. A shipped kind's fields are frozen, so an event with
/// attendees is a kind of its own, and an event without keeps printing as `CalendarEvent`.
pub const CALENDAR_INVITE: Constructor = (
    "CalendarInvite",
    &["account", "title", "when", "place", "attendees"],
);
pub const MICROSOFT_CALENDAR_EVENT: Constructor = (
    "MicrosoftCalendarEvent",
    &["account", "title", "when", "place"],
);

fn event_in(account: &EmailAddress, provider: Provider, event: &NewEvent) -> String {
    format!(
        "add {} to {account}'s {} calendar",
        event.sentence(),
        provider.label()
    )
}

/// A consent act, which has one field, the account it signs in.
fn consent_of(value: &Value, slot: Slot) -> Result<Act, ProdromeError> {
    Ok(Act::Consent {
        slot,
        account: Fields::of(value, slot.constructor())?.get("account")?,
    })
}

// By hand: its reads refuse as `Fields` does.
impl Literal for Act {
    fn to_value(&self) -> Value {
        match self {
            Act::Consent { slot, account } => record(slot.constructor(), vec![account.to_value()]),
            Act::Secret { name, why } => record(SECRET, vec![name.to_value(), why.to_value()]),
            Act::Web { request, rule } => record(WEB, vec![request.to_value(), rule.to_value()]),
            Act::Patch {
                repo,
                visibility,
                base,
                patch,
                message,
            } => record(
                PATCH,
                vec![
                    repo.to_value(),
                    visibility.to_value(),
                    base.to_value(),
                    patch.to_value(),
                    message.to_value(),
                ],
            ),
            Act::DriveRead { path, size } => {
                record(DRIVE_READ, vec![path.to_value(), size.to_value()])
            }
            Act::CodingSession { task } => record(CODING_SESSION, vec![task.to_value()]),
            Act::Device(enrolment) => record(
                DEVICE,
                vec![
                    Value::str(enrolment.actor.as_str()),
                    Value::str(enrolment.key.as_str()),
                ],
            ),
            Act::SignIn { since } => record(SIGN_IN, vec![since.to_value()]),
            Act::SignInCode { url } => record(SIGN_IN_CODE, vec![url.to_value()]),
            Act::UnlockStore { after } => record(UNLOCK_STORE, vec![after.to_value()]),
            Act::Connect { connection } => record(CONNECT, vec![connection.to_value()]),
            Act::Disconnect { connection } => record(DISCONNECT, vec![connection.to_value()]),
            Act::Grant { plugin, origin } => {
                record(GRANT, vec![plugin.to_value(), origin.to_value()])
            }
            Act::GoogleClient { redirect } => record(GOOGLE_CLIENT, vec![redirect.to_value()]),
            Act::GoogleSignIn { account, scopes } => {
                record(GOOGLE_SIGN_IN, vec![account.to_value(), scopes.to_value()])
            }
            Act::AuthCode { grant, account } => {
                record(AUTH_CODE, vec![Value::str(grant), account.to_value()])
            }
            Act::CalendarEvent {
                account,
                provider,
                event,
            } => {
                let mut fields = vec![
                    account.to_value(),
                    Value::str(event.title.as_str()),
                    Value::str(event.when.print()),
                    Value::str(&event.place),
                ];
                let constructor = match (provider, event.attendees.is_empty()) {
                    (Provider::Microsoft, _) => MICROSOFT_CALENDAR_EVENT,
                    (Provider::Google, true) => CALENDAR_EVENT,
                    (Provider::Google, false) => {
                        fields.push(
                            event
                                .attendees
                                .iter()
                                .map(|attendee| attendee.as_str().to_owned())
                                .collect::<Vec<_>>()
                                .to_value(),
                        );
                        CALENDAR_INVITE
                    }
                };
                record(constructor, fields)
            }
            Act::Erase { fact, keys } => record(
                ERASE,
                vec![
                    fact.0.to_value(),
                    keys.iter()
                        .map(|key| key.as_str().to_owned())
                        .collect::<Vec<_>>()
                        .to_value(),
                ],
            ),
            Act::Afresh { conversation, turn } => {
                record(AFRESH, vec![conversation.to_value(), turn.to_value()])
            }
            Act::Retract { node } => record(RETRACT, vec![node.to_value()]),
            Act::Noise { sender, message } => {
                record(NOISE, vec![sender.to_value(), message.to_value()])
            }
            Act::Restore { card } => record(RESTORE, vec![card.to_string().to_value()]),
        }
    }

    fn from_value(value: &Value) -> Result<Self, ProdromeError> {
        let name = arm(value)?;
        if let Some(slot) = Slot::of_constructor(name) {
            return consent_of(value, slot);
        }
        Ok(match name {
            "Secret" => {
                let fields = Fields::of(value, SECRET)?;
                Act::Secret {
                    name: fields.get("name")?,
                    why: fields.get("why")?,
                }
            }
            "Web" => {
                let fields = Fields::of(value, WEB)?;
                Act::Web {
                    request: fields.get("request")?,
                    rule: fields.get("rule")?,
                }
            }
            "Patch" => {
                let fields = Fields::of(value, PATCH)?;
                Act::Patch {
                    repo: fields.get("repo")?,
                    visibility: fields.get("visibility")?,
                    base: fields.get("base")?,
                    patch: fields.get("patch")?,
                    message: fields.get("message")?,
                }
            }
            "DriveRead" => {
                let fields = Fields::of(value, DRIVE_READ)?;
                Act::DriveRead {
                    path: fields.get("path")?,
                    size: fields.get("size")?,
                }
            }
            "CodingSession" => Act::CodingSession {
                task: Fields::of(value, CODING_SESSION)?.get("task")?,
            },
            "Device" => {
                let fields = Fields::of(value, DEVICE)?;
                Act::Device(Enrolment {
                    actor: prodrome_data::event::Actor::new(fields.get::<String>("actor")?)?,
                    key: prodrome_data::sign::PublicKey::new(fields.get::<String>("key")?)?,
                })
            }
            "SignIn" => Act::SignIn {
                since: Fields::of(value, SIGN_IN)?.get("since")?,
            },
            "SignInCode" => Act::SignInCode {
                url: Fields::of(value, SIGN_IN_CODE)?.get("url")?,
            },
            "UnlockStore" => Act::UnlockStore {
                after: Fields::of(value, UNLOCK_STORE)?.get("after")?,
            },
            "Connect" => Act::Connect {
                connection: Fields::of(value, CONNECT)?.get("connection")?,
            },
            "Disconnect" => Act::Disconnect {
                connection: Fields::of(value, DISCONNECT)?.get("connection")?,
            },
            "Grant" => {
                let fields = Fields::of(value, GRANT)?;
                Act::Grant {
                    plugin: fields.get("plugin")?,
                    origin: fields.get("origin")?,
                }
            }
            arm @ ("GoogleClient"
            | "GoogleSignIn"
            | "AuthCode"
            | "CalendarEvent"
            | "CalendarInvite"
            | "MicrosoftCalendarEvent") => google(value, arm)?,
            "Erase" => {
                let fields = Fields::of(value, ERASE)?;
                Act::Erase {
                    fact: memory::FactId(fields.get("fact")?),
                    keys: fields
                        .get::<Vec<String>>("keys")?
                        .into_iter()
                        .map(|key| {
                            locked_text::KeyName::new(key)
                                .map_err(|failed| ProdromeError::invalid(failed.to_string()))
                        })
                        .collect::<Result<_, _>>()?,
                }
            }
            "Afresh" => afresh(value)?,
            "Noise" => noise(value)?,
            "Restore" => restore(value)?,
            "Retract" => Act::Retract {
                node: Fields::of(value, RETRACT)?.get("node")?,
            },
            other => return Err(no_arm("Act", other)),
        })
    }
}

fn afresh(value: &Value) -> Result<Act, ProdromeError> {
    let fields = Fields::of(value, AFRESH)?;
    Ok(Act::Afresh {
        conversation: fields.get("conversation")?,
        turn: fields.get("turn")?,
    })
}

fn restore(value: &Value) -> Result<Act, ProdromeError> {
    Ok(Act::Restore {
        card: Fields::of(value, RESTORE)?
            .get::<String>("card")?
            .parse()
            .map_err(|failed| ProdromeError::invalid(format!("card: {failed}")))?,
    })
}

fn noise(value: &Value) -> Result<Act, ProdromeError> {
    let fields = Fields::of(value, NOISE)?;
    Ok(Act::Noise {
        sender: fields.get("sender")?,
        message: fields.get("message")?,
    })
}

/// A node's content name as its text, as serde spells it.
mod node_text {
    use prodrome_data::event::Hash;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(node: &Hash, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&node.to_hex())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Hash, D::Error> {
        Hash::new(&String::deserialize(from)?).map_err(serde::de::Error::custom)
    }
}

fn google(value: &Value, arm: &str) -> Result<Act, ProdromeError> {
    Ok(match arm {
        "GoogleClient" => Act::GoogleClient {
            redirect: Fields::of(value, GOOGLE_CLIENT)?.get("redirect")?,
        },
        "GoogleSignIn" => {
            let fields = Fields::of(value, GOOGLE_SIGN_IN)?;
            Act::GoogleSignIn {
                account: fields.get("account")?,
                scopes: fields.get("scopes")?,
            }
        }
        "AuthCode" => {
            let fields = Fields::of(value, AUTH_CODE)?;
            Act::AuthCode {
                grant: fields.get("grant")?,
                account: fields.get("account")?,
            }
        }
        "CalendarEvent" | "CalendarInvite" | "MicrosoftCalendarEvent" => {
            let (provider, constructor) = match arm {
                "CalendarEvent" => (Provider::Google, CALENDAR_EVENT),
                "CalendarInvite" => (Provider::Google, CALENDAR_INVITE),
                _ => (Provider::Microsoft, MICROSOFT_CALENDAR_EVENT),
            };
            let fields = Fields::of(value, constructor)?;
            let when = suzatary_google::calendar::When::parse(&fields.get::<String>("when")?)
                .map_err(|refused| ProdromeError::invalid(refused.to_string()))?;
            let attendees = if constructor == CALENDAR_INVITE {
                fields.get::<Vec<EmailAddress>>("attendees")?
            } else {
                Vec::new()
            };
            Act::CalendarEvent {
                account: fields.get("account")?,
                provider,
                event: NewEvent::new(
                    &fields.get::<String>("title")?,
                    when,
                    &fields.get::<String>("place")?,
                )
                .map_err(ProdromeError::invalid)?
                .inviting(attendees),
            }
        }
        other => return Err(no_arm("Act", other)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use suzatary_mail::mail::address::EmailAddress;

    fn auth() -> Act {
        Act::Consent {
            slot: Slot::Imap,
            account: EmailAddress::new("ada@example.com").expect("a shaped address"),
        }
    }

    /// Each slot's consent prints as the constructor a shipped store holds, and reads back.
    #[test]
    fn each_consent_prints_under_its_shipped_constructor() {
        let account = EmailAddress::new("ada@example.com").expect("a shaped address");
        for (slot, printed, sentence) in [
            (
                Slot::Imap,
                "Auth(account='ada@example.com')",
                "authorise ada@example.com to sync mail (IMAP)",
            ),
            (
                Slot::Smtp,
                "AuthSend(account='ada@example.com')",
                "authorise ada@example.com to send mail (SMTP)",
            ),
            (
                Slot::Calendar,
                "AuthCalendar(account='ada@example.com')",
                "authorise ada@example.com for calendars (Graph)",
            ),
        ] {
            let act = Act::Consent {
                slot,
                account: account.clone(),
            };
            assert_eq!(act.sentence(Release::none()), sentence);
            assert_eq!(act.kind(), slot.kind());
            assert_eq!(
                prodrome_data::literal::print_literal(&act.to_value()),
                printed
            );
            assert_eq!(Act::from_value(&act.to_value()).as_ref(), Ok(&act));
        }
    }

    #[test]
    fn the_sign_in_acts_round_trip_as_literals() {
        for act in [
            Act::UnlockStore { after: None },
            Act::UnlockStore {
                after: Some("proposal:setup/3".parse().expect("a reference")),
            },
            Act::SignIn { since: None },
            Act::SignIn {
                since: Some("no model has answered since 2026-10-07 09:00 UTC".to_owned()),
            },
            Act::SignInCode {
                url: crate::secretary::sign_in::SignInUrl::parse(
                    "https://sign-in.example.test/oauth/authorize?code=true&state=s",
                )
                .expect("a link"),
            },
        ] {
            assert_eq!(Act::from_value(&act.to_value()).as_ref(), Ok(&act));
        }
    }

    /// An unlock card names the card it follows by its reference, and an `after` that is no
    /// proposal's reference is refused on reading.
    #[test]
    fn an_unlock_card_names_the_card_it_follows_by_reference() {
        let act = Act::UnlockStore {
            after: Some(ProposalRef {
                conversation: suzatary_base::conversation_id::ConversationId::new("setup")
                    .expect("a slug"),
                index: 3,
            }),
        };
        assert_eq!(
            prodrome_data::literal::print_literal(&act.to_value()),
            "UnlockStore(after='proposal:setup/3')"
        );
        let unparsed = record(
            UNLOCK_STORE,
            vec![prodrome_data::literal::Value::str("the third card")],
        );
        assert!(Act::from_value(&unparsed).is_err());
        let a_todo = record(
            UNLOCK_STORE,
            vec![prodrome_data::literal::Value::str("todo:life/reply")],
        );
        assert!(Act::from_value(&a_todo).is_err(), "a todo is no card");
    }

    /// The Google acts read back as they were stored, as literals and as JSON, and a stored
    /// event no constructor admits is refused.
    #[test]
    fn the_google_acts_round_trip() {
        let account = EmailAddress::new("ada@example.test").expect("an address");
        for act in [
            Act::GoogleClient {
                redirect: suzatary_google::google::RedirectUri::of_app("https://box.example.test")
                    .expect("a callback"),
            },
            Act::GoogleSignIn {
                account: account.clone(),
                scopes: suzatary_google::google::Scopes::all(),
            },
            Act::CalendarEvent {
                account: account.clone(),
                provider: Provider::Microsoft,
                event: suzatary_google::calendar::NewEvent::new(
                    "Dentist",
                    suzatary_google::calendar::When::parse(
                        "2026-10-20T14:00:00Z/2026-10-20T14:45:00Z",
                    )
                    .expect("a span"),
                    "Main St 4",
                )
                .expect("an event"),
            },
        ] {
            assert_eq!(Act::from_value(&act.to_value()).as_ref(), Ok(&act));
            let printed = serde_json::to_string(&act).expect("serialises");
            assert_eq!(
                serde_json::from_str::<Act>(&printed).expect("reads back"),
                act
            );
        }
        let untitled = record(
            CALENDAR_EVENT,
            vec![
                account.to_value(),
                Value::str(""),
                Value::str("2026-10-20/2026-10-21"),
                Value::str(""),
            ],
        );
        assert!(Act::from_value(&untitled).is_err());
    }

    /// A stored format: the act of a table's sign-in reads back as printed, as a literal and as
    /// JSON, and its stored name is the one the box has printed since it was added.
    #[test]
    fn an_auth_code_act_round_trips_as_a_literal_and_as_json() {
        let act = Act::AuthCode {
            grant: "PLUGIN_GMAIL_ACCOUNT".to_owned(),
            account: EmailAddress::new("ada@example.test").expect("an address"),
        };
        assert_eq!(Act::from_value(&act.to_value()).as_ref(), Ok(&act));
        let printed = serde_json::to_string(&act).expect("serialises");
        assert_eq!(
            printed,
            r#"{"kind":"auth_code","grant":"PLUGIN_GMAIL_ACCOUNT","account":"ada@example.test"}"#
        );
        assert_eq!(
            serde_json::from_str::<Act>(&printed).expect("reads back"),
            act
        );
    }

    #[test]
    fn an_act_round_trips_and_names_itself() {
        let act = auth();
        let printed = serde_json::to_string(&act).expect("an act serialises");
        assert!(printed.contains(r#""kind":"auth""#), "{printed}");
        assert!(
            printed.contains(r#""account":"ada@example.com""#),
            "{printed}"
        );
        let read: Act = serde_json::from_str(&printed).expect("and reads back");
        assert_eq!(read, act);
    }

    /// An act stored before it named a provider was Google's: its bytes read as Google's and print
    /// back unchanged, as a literal and as JSON.
    #[test]
    fn a_calendar_event_stored_before_the_provider_reads_as_google_and_prints_back() {
        let old = "CalendarEvent(account='ada@example.com', title='Dentist', \
                   when='2026-10-20T14:00:00Z/2026-10-20T14:45:00Z', place='Main St 4')";
        let value = record(
            CALENDAR_EVENT,
            vec![
                Value::str("ada@example.com"),
                Value::str("Dentist"),
                Value::str("2026-10-20T14:00:00Z/2026-10-20T14:45:00Z"),
                Value::str("Main St 4"),
            ],
        );
        assert_eq!(prodrome_data::literal::print_literal(&value), old);
        let act = Act::from_value(&value).expect("reads");
        let Act::CalendarEvent { provider, .. } = &act else {
            panic!("{act:?}");
        };
        assert_eq!(*provider, Provider::Google);
        assert_eq!(prodrome_data::literal::print_literal(&act.to_value()), old);
        assert_eq!(
            act.sentence(Release::none()),
            "add “Dentist”, 2026-10-20 14:00 to 14:45 UTC, at Main St 4 to ada@example.com's \
             Google calendar"
        );
        let json = r#"{"kind":"calendar_event","account":"ada@example.com","event":{"title":"Dentist","when":"2026-10-20T14:00:00Z/2026-10-20T14:45:00Z","place":"Main St 4"}}"#;
        let read: Act = serde_json::from_str(json).expect("reads");
        assert_eq!(read, act);
        assert_eq!(serde_json::to_string(&read).expect("prints"), json);
    }

    /// An event with attendees is stored as `CalendarInvite`, as a literal and as JSON; one
    /// without keeps its old bytes (the test above).
    #[test]
    fn a_calendar_event_with_attendees_is_stored_as_an_invite_and_reads_back() {
        let stored = "CalendarInvite(account='ada@example.com', title='Dentist', \
                      when='2026-10-20T14:00:00Z/2026-10-20T14:45:00Z', place='', \
                      attendees=('bea@example.test', 'cy@example.test'))";
        let json = r#"{"kind":"calendar_event","account":"ada@example.com","event":{"title":"Dentist","when":"2026-10-20T14:00:00Z/2026-10-20T14:45:00Z","place":"","attendees":["bea@example.test","cy@example.test"]}}"#;
        let act: Act = serde_json::from_str(json).expect("reads");
        assert_eq!(
            prodrome_data::literal::print_literal(&act.to_value()),
            stored
        );
        assert_eq!(Act::from_value(&act.to_value()).expect("reads"), act);
        assert_eq!(serde_json::to_string(&act).expect("prints"), json);
    }
}
