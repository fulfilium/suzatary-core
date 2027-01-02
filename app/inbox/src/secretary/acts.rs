//! An act the box performs itself when the owner taps its proposal.
//!
//! A consent names its slot and has no `scope` field on purpose: each slot is a grant of its own in
//! its plugin's table, so a leaked read token still cannot send.

use suzatary_base::drive_path::DrivePath;
use suzatary_signatures::signatures::Enrolment;

use crate::secretary::calendar_insert::CalendarInsert;
use crate::secretary::slot_consent::SlotConsent;
use prodrome_data::literal::codec::Literal;
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::reference::ProposalRef;
use suzatary_connect::connect::Connection;
use suzatary_connect::settings::Help;
use suzatary_mail::mail::address::EmailAddress;
use suzatary_memory::secretary::locked_text;
use suzatary_memory::secretary::memory;
use suzatary_services::group::Group;
use suzatary_services::plugin::Release;
use suzatary_services::plugin::Steps;

#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(crate = prodrome_data)]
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
    DriveRead {
        path: DrivePath,
        /// Its size in bytes as listed when asked, for the card.
        size: Option<u64>,
    },
    /// Start a cloud coding session with this task; it spends the owner's usage, so only the owner acts.
    CodingSession {
        /// What the session is asked to do, as the fire sends it.
        task: crate::coding::Task,
    },
    /// Trust a new device's key (SPEC law 42), on a tap a trusted device endorses.
    Device(Enrolment),
    /// Sign the model in: the tap runs the sign-in on the box, which files the code's card.
    SignIn {
        /// The episode in the box's words, when a model last answered; `None` before any has.
        since: Option<String>,
    },
    /// No `code` field on purpose: the code travels only in the tap's body, and its token only
    /// into the secret store.
    SignInCode {
        url: crate::secretary::sign_in::SignInUrl,
    },
    /// Ask the secret store again, which could not answer for a declared name; the passphrase is
    /// typed at the box.
    UnlockStore {
        /// Where the last unlock card not answered no was asked, so a store that answers and
        /// locks again is a new card.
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
    /// Sign an account in to the authorization-code grant its table declares, bound to the
    /// tapping owner. The grant is named as the table declares it, and the tap looks it up
    /// there, so a card cannot outlive its table.
    AuthCode {
        grant: String,
        account: EmailAddress,
    },
    /// Write one event into the account's own calendar.
    CalendarEvent(CalendarInsert),
    /// Erase these words, which may restate a forgotten fact its erasure left in other words.
    Erase {
        fact: memory::FactId,
        keys: std::collections::BTreeSet<locked_text::KeyName>,
    },
    /// Retract the summary `node` shows, as the memory page's Wrong does.
    Retract { node: prodrome_data::event::Hash },
    /// Ask the owner's request again in a fresh topic, copying turn `turn` only while it is the owner's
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
    Consent(SlotConsent),
}

/// What performing an act does outside this box. A look changes nothing there, so its failure is
/// an answer as its page is: one tap settles it, and asking again is a new look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Does {
    Looks,
    Changes,
}

impl Act {
    #[must_use]
    pub const fn does(&self) -> Does {
        match self {
            Act::Web { .. } | Act::DriveRead { .. } => Does::Looks,
            Act::Consent(_)
            | Act::Secret { .. }
            | Act::Patch { .. }
            | Act::CodingSession { .. }
            | Act::Device(_)
            | Act::SignIn { .. }
            | Act::SignInCode { .. }
            | Act::UnlockStore { .. }
            | Act::Connect { .. }
            | Act::Disconnect { .. }
            | Act::Grant { .. }
            | Act::AuthCode { .. }
            | Act::CalendarEvent(_)
            | Act::Erase { .. }
            | Act::Afresh { .. }
            | Act::Retract { .. }
            | Act::Noise { .. }
            | Act::Restore { .. } => Does::Changes,
        }
    }

    /// Its kind, one stable token a verb's answer names it by.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Act::Consent(consent) => consent.slot.kind(),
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
            Act::AuthCode { .. } => "auth_code",
            Act::CalendarEvent(_) => "calendar_event",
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
            Act::Consent(consent) => consent.slot.sentence(&consent.account),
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
            Act::AuthCode { grant, account } => format!(
                "{}: the box opens the provider's consent page, and the provider sends you back \
                 here",
                match signs_in_for(grant, release) {
                    Some(what) => format!("sign in for the {what} of {account}"),
                    None => format!("sign {account} in to its provider"),
                }
            ),
            Act::CalendarEvent(insert) => insert.sentence(),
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

/// What the sign-in of `grant` brings, as the setup that asks for it says: one address can owe a
/// sign-in for its mail and another for its calendar.
#[must_use]
pub fn signs_in_for(grant: &str, release: &Release) -> Option<&'static str> {
    let asks = |steps: &Steps| match steps {
        Steps::Account(account) => {
            (account.consents.iter()).any(|sign_in| sign_in.grant.as_str() == grant)
        }
        Steps::Link(_) => false,
    };
    let (_, setup) = release.setups().find(|(_, setup)| asks(setup.steps()))?;
    match setup.group() {
        Group::Mail => Some("mail"),
        Group::Calendar => Some("calendar"),
        Group::Storage
        | Group::Drive
        | Group::Models
        | Group::Notifications
        | Group::Coding
        | Group::Plugins
        | Group::Box => None,
    }
}

fn connecting(connection: &Connection) -> String {
    let then = if connection.steps().is_empty() {
        ""
    } else {
        ", then asks for each step it needs"
    };
    format!(
        "connect {}: the box writes {} into the instance file{then}",
        connection.called(),
        connection.writes()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secretary::inbox_event::{InboxEvent, InboxVocabulary};
    use prodrome_data::event::EventVocabulary;
    use prodrome_data::literal::{ProdromeError, parse_literal};

    fn read(stored: &str) -> Result<Act, ProdromeError> {
        parse_literal(
            stored,
            &EventVocabulary::<InboxEvent>::new(&InboxVocabulary),
        )
        .and_then(Act::from_value)
    }

    #[test]
    fn a_consent_and_a_calendar_event_say_what_the_owner_allows() {
        for (stored, sentence) in [
            (
                "Auth(account='ada@example.com')",
                "authorise ada@example.com to sync mail (IMAP)",
            ),
            (
                "AuthSend(account='ada@example.com')",
                "authorise ada@example.com to send mail (SMTP)",
            ),
            (
                "AuthCalendar(account='ada@example.com')",
                "authorise ada@example.com for calendars (Graph)",
            ),
            (
                "CalendarEvent(account='ada@example.com', title='Dentist', \
                 when='2026-10-20T14:00:00Z/2026-10-20T14:45:00Z', place='Main St 4')",
                "add “Dentist”, 2026-10-20 14:00 to 14:45 UTC, at Main St 4 to \
                 ada@example.com's Google calendar",
            ),
        ] {
            let act = read(stored).expect("a stored act");
            assert_eq!(act.sentence(Release::none()), sentence);
        }
    }

    /// An `after` that is no proposal's reference is refused on reading.
    #[test]
    fn an_unlock_card_names_the_card_it_follows_by_reference() {
        assert!(read("UnlockStore(after='proposal:setup/3')").is_ok());
        for no_card in ["the third card", "todo:life/reply"] {
            assert!(
                read(&format!("UnlockStore(after='{no_card}')")).is_err(),
                "{no_card}"
            );
        }
    }
}
