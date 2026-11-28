//! What a Microsoft account can let the box do, one slot of the token store each.

use prodrome_data::literal::codec::Constructor;

use super::address::EmailAddress;

/// A device-code consent an account gives the box. Each slot is a grant of its own, so a token
/// for one never serves another. Every other fact about a consent derives from the slot here.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    ts_rs::TS,
)]
#[ts(rename = "ConsentSlot")]
pub enum Slot {
    /// Read the account's mail over IMAP.
    #[serde(rename = "auth")]
    Imap,
    /// Send the account's mail over SMTP.
    #[serde(rename = "auth_send")]
    Smtp,
    /// Read and edit the account's calendars through Graph.
    #[serde(rename = "auth_calendar")]
    Calendar,
}

/// What a consent's card says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardWords {
    pub heading: &'static str,
    pub button: &'static str,
    pub question: String,
    pub yes: &'static str,
    /// The running line.
    pub done: String,
}

impl Slot {
    pub const ALL: [Slot; 3] = [Slot::Imap, Slot::Smtp, Slot::Calendar];

    /// The token store's slot, which is also the `--scope` of `suzatary auth`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Slot::Imap => "imap",
            Slot::Smtp => "smtp",
            Slot::Calendar => "calendar",
        }
    }

    /// The kind of the act that asks for this consent, in JSON and on the wire.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Slot::Imap => "auth",
            Slot::Smtp => "auth_send",
            Slot::Calendar => "auth_calendar",
        }
    }

    /// The constructor the inbox stores this consent's act under. These three are shipped, so
    /// their fields never change; a new slot adds a constructor.
    #[must_use]
    pub const fn constructor(self) -> Constructor {
        match self {
            Slot::Imap => ("Auth", &["account"]),
            Slot::Smtp => ("AuthSend", &["account"]),
            Slot::Calendar => ("AuthCalendar", &["account"]),
        }
    }

    #[must_use]
    pub fn of_kind(kind: &str) -> Option<Slot> {
        Slot::ALL.into_iter().find(|slot| slot.kind() == kind)
    }

    #[must_use]
    pub fn of_constructor(name: &str) -> Option<Slot> {
        Slot::ALL
            .into_iter()
            .find(|slot| slot.constructor().0 == name)
    }

    /// The imperative a card and a turn both print.
    #[must_use]
    pub fn sentence(self, account: &EmailAddress) -> String {
        match self {
            Slot::Imap => format!("authorise {account} to sync mail (IMAP)"),
            Slot::Smtp => format!("authorise {account} to send mail (SMTP)"),
            Slot::Calendar => format!("authorise {account} for calendars (Graph)"),
        }
    }

    /// Why the box asks, when a connection's step lacks this consent.
    #[must_use]
    pub fn why_asked(self, account: &EmailAddress) -> String {
        match self {
            Slot::Imap => format!("Sign in to {account} so the box can read its mail."),
            Slot::Smtp => format!("{account} reads its mail and holds no sign-in to send it"),
            Slot::Calendar => format!("{account} holds no sign-in for its calendars"),
        }
    }

    /// Whether the grant lets the box send mail: the one fact `Sending` reads, so a new slot says
    /// whether it sends where it is declared.
    #[must_use]
    pub const fn sends(self) -> bool {
        match self {
            Slot::Imap | Slot::Calendar => false,
            Slot::Smtp => true,
        }
    }

    /// The word a lack of this consent is stored under.
    #[must_use]
    pub const fn lack_word(self) -> &'static str {
        match self {
            Slot::Imap => "microsoft-read",
            Slot::Smtp => "microsoft-send",
            Slot::Calendar => "microsoft-calendar",
        }
    }

    /// What the account has not let the box do, when it lacks this consent.
    #[must_use]
    pub const fn lets(self) -> &'static str {
        match self {
            Slot::Imap => "read its mail",
            Slot::Smtp => "send its mail",
            Slot::Calendar => "write its calendar",
        }
    }

    /// What the owner does after the button that begins the fix.
    #[must_use]
    pub const fn then(self) -> &'static str {
        match self {
            Slot::Imap | Slot::Smtp => {
                "enter the code it shows on Microsoft's page, then tap Try again"
            }
            Slot::Calendar => {
                "enter the code it shows on Microsoft's page, then tap Try again to add the event"
            }
        }
    }

    /// What a template's step asks of the person, before any account is chosen.
    #[must_use]
    pub const fn step_shape(self) -> &'static str {
        match self {
            Slot::Imap => {
                "tap the account's sign-in card, open the link it shows and type the code it shows"
            }
            Slot::Smtp => {
                "tap its second sign-in card the same way, which lets the box send mail from it"
            }
            Slot::Calendar => {
                "tap its calendar sign-in card the same way, which lets the box read and edit its calendars"
            }
        }
    }

    /// What a card lists the step as, for `account`.
    #[must_use]
    pub fn step(self, account: &EmailAddress) -> String {
        match self {
            Slot::Imap => format!("sign {account} in from its card"),
            Slot::Smtp => format!("sign {account} in to send mail from its card"),
            Slot::Calendar => format!("sign {account} in for its calendars from its card"),
        }
    }

    /// What a connection lacks while this consent is not held.
    #[must_use]
    pub const fn missing(self) -> &'static str {
        match self {
            Slot::Imap => "its sign-in to read mail",
            Slot::Smtp => "its sign-in to send mail",
            Slot::Calendar => "its sign-in for calendars",
        }
    }

    /// The card that asks for this consent.
    #[must_use]
    pub fn card(self, account: &str, sentence: &str) -> CardWords {
        let signing_in = |title, question: &str, yes, done: &str| CardWords {
            heading: title,
            button: title,
            question: format!("Sign {account} in to {question}"),
            yes,
            done: format!("running: authorising {account} {done}"),
        };
        match self {
            Slot::Imap => CardWords {
                heading: "Proposed act",
                button: "Run",
                question: question_of(sentence),
                yes: "Yes, run it",
                done: format!("running: authorising {account}"),
            },
            Slot::Smtp => signing_in(
                "Sign in to send",
                "send mail? The box shows a code to enter on Microsoft's page; reading is not touched.",
                "Yes, sign in to send",
                "to send",
            ),
            Slot::Calendar => signing_in(
                "Sign in for calendars",
                "read and edit its calendars? The box shows a code to enter on Microsoft's page; mail is not touched. An administrator of the account's organisation may have to approve the app first.",
                "Yes, sign in for calendars",
                "for calendars",
            ),
        }
    }
}

fn question_of(sentence: &str) -> String {
    let mut chars = sentence.chars();
    chars.next().map_or_else(String::new, |first| {
        format!("{}{}?", first.to_uppercase(), chars.as_str())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::oauth::{Calendar, Imap, Protocol, Smtp};

    /// Each slot is named once everywhere it is read, and its token slot is the protocol's.
    #[test]
    fn the_slots_are_told_apart_and_name_their_protocols() {
        let slot_of = [Imap::SLOT, Smtp::SLOT, Calendar::SLOT];
        for (slot, protocol) in Slot::ALL.into_iter().zip(slot_of) {
            assert_eq!(slot.name(), protocol);
            assert_eq!(Slot::of_kind(slot.kind()), Some(slot));
            assert_eq!(Slot::of_constructor(slot.constructor().0), Some(slot));
            assert_eq!(
                serde_json::to_value(slot).expect("serialises"),
                serde_json::json!(slot.kind())
            );
        }
        for (this, that) in Slot::ALL.into_iter().zip(Slot::ALL.into_iter().skip(1)) {
            assert_ne!(this.kind(), that.kind());
            assert_ne!(this.constructor().0, that.constructor().0);
        }
    }
}
