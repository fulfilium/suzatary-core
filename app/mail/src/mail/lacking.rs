//! A grant a card's effect needs and the box does not hold, stored as `<word>:<account>` or
//! `google-client`.

use std::fmt;
use std::str::FromStr;

use super::address::EmailAddress;
use super::slot::Slot;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lacking {
    /// `account` holds no consent for `slot`.
    Consent {
        account: EmailAddress,
        slot: Slot,
    },
    /// Earlier boxes stored these two lacks of a sign-in with Google. No card gives either now,
    /// and a stored lack is read for ever, so each still prints and reads.
    GoogleCalendar(EmailAddress),
    GoogleSend(EmailAddress),
    GoogleClient,
}

const GOOGLE_CALENDAR: &str = "google-calendar";
const GOOGLE_SEND: &str = "google-send";
const GOOGLE_CLIENT: &str = "google-client";

impl Lacking {
    #[must_use]
    pub fn sentence(&self) -> String {
        let (account, lets, then) = match self {
            Lacking::Consent { account, slot } => (account, slot.lets(), slot.then()),
            Lacking::GoogleCalendar(account) => (
                account,
                "write its calendar",
                "press Allow on Google's page, and the box adds the event",
            ),
            Lacking::GoogleSend(account) => (
                account,
                "send its mail",
                "press Allow on Google's page, then tap Try again to send",
            ),
            Lacking::GoogleClient => {
                return format!(
                    "Nothing was done: the box keeps no Google client, through which every Google \
                     account signs in. Tap {}: its card asks for the client once. Then tap Try again.",
                    self.label()
                );
            }
        };
        format!(
            "Nothing was done: {account} has not let the box {lets}. Tap {}, then {then}.",
            self.label()
        )
    }

    /// What the button that begins the fix says.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Lacking::Consent { account, .. }
            | Lacking::GoogleCalendar(account)
            | Lacking::GoogleSend(account) => format!("Connect {account}"),
            Lacking::GoogleClient => "Set up Google".to_owned(),
        }
    }
}

impl fmt::Display for Lacking {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Lacking::Consent { account, slot } => write!(f, "{}:{account}", slot.lack_word()),
            Lacking::GoogleCalendar(account) => write!(f, "{GOOGLE_CALENDAR}:{account}"),
            Lacking::GoogleSend(account) => write!(f, "{GOOGLE_SEND}:{account}"),
            Lacking::GoogleClient => f.write_str(GOOGLE_CLIENT),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("a lacked grant is <grant>:<account> or {GOOGLE_CLIENT}, got {0:?}")]
pub struct NotALack(pub String);

impl FromStr for Lacking {
    type Err = NotALack;

    fn from_str(text: &str) -> Result<Self, NotALack> {
        if text == GOOGLE_CLIENT {
            return Ok(Lacking::GoogleClient);
        }
        let refused = || NotALack(text.to_owned());
        let (word, account) = text.split_once(':').ok_or_else(refused)?;
        let account = EmailAddress::new(account).map_err(|_| refused())?;
        match word {
            GOOGLE_CALENDAR => Ok(Lacking::GoogleCalendar(account)),
            GOOGLE_SEND => Ok(Lacking::GoogleSend(account)),
            _ => Slot::ALL
                .into_iter()
                .find(|slot| slot.lack_word() == word)
                .map(|slot| Lacking::Consent { account, slot })
                .ok_or_else(refused),
        }
    }
}

impl TryFrom<String> for Lacking {
    type Error = NotALack;

    fn try_from(text: String) -> Result<Self, NotALack> {
        text.parse()
    }
}

prodrome_data::text_literal!(
    Lacking => ToString::to_string,
);

#[cfg(test)]
mod tests {
    use super::*;

    /// Every lack reads back from the literal it prints, and a literal of no lack is refused.
    #[test]
    fn a_lack_reads_back_from_its_literal() {
        let account = EmailAddress::new("ada@example.test").expect("an address");
        let every = Slot::ALL
            .map(|slot| Lacking::Consent {
                account: account.clone(),
                slot,
            })
            .into_iter()
            .chain([
                Lacking::GoogleCalendar(account.clone()),
                Lacking::GoogleSend(account.clone()),
                Lacking::GoogleClient,
            ]);
        for lack in every {
            assert_eq!(
                lack.to_string().parse::<Lacking>(),
                Ok(lack.clone()),
                "{lack}"
            );
        }
        for bad in [
            "",
            "google-calendar",
            "google-calendar:",
            "google-calendar:not an address",
            "calendar:ada@example.test",
            "google-client:ada@example.test",
        ] {
            assert!(bad.parse::<Lacking>().is_err(), "{bad:?}");
        }
    }

    /// A lack stored before the slots existed still reads: its words and its form are shipped.
    #[test]
    fn a_stored_lack_of_each_shipped_grant_reads() {
        let account = EmailAddress::new("ada@example.test").expect("an address");
        for (stored, lack) in [
            (
                "google-calendar:ada@example.test",
                Lacking::GoogleCalendar(account.clone()),
            ),
            (
                "google-send:ada@example.test",
                Lacking::GoogleSend(account.clone()),
            ),
            (
                "microsoft-send:ada@example.test",
                Lacking::Consent {
                    account: account.clone(),
                    slot: Slot::Smtp,
                },
            ),
            (
                "microsoft-calendar:ada@example.test",
                Lacking::Consent {
                    account: account.clone(),
                    slot: Slot::Calendar,
                },
            ),
        ] {
            assert_eq!(stored.parse::<Lacking>(), Ok(lack.clone()));
            assert_eq!(lack.to_string(), stored);
        }
    }
}
