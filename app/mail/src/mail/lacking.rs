//! A grant a card's effect needs and the box does not hold, stored as `<grant>:<account>` or
//! `google-client`.

use std::fmt;
use std::str::FromStr;

use super::address::EmailAddress;
use super::slot::Slot;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lacking {
    /// `account` holds no `grant`.
    Grant {
        account: EmailAddress,
        grant: Grant,
    },
    GoogleClient,
}

/// One grant an account gives the box, by what it lets the box do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grant {
    /// Write the Google account's calendar: a sign-in with Google.
    GoogleCalendar,
    /// Send as the Google account: a sign-in with Google.
    GoogleSend,
    /// A Microsoft account's device-code consent, kept apart from every other slot's.
    Microsoft(Slot),
}

impl Grant {
    pub fn all() -> impl Iterator<Item = Grant> {
        [Grant::GoogleCalendar, Grant::GoogleSend]
            .into_iter()
            .chain(Slot::ALL.map(Grant::Microsoft))
    }

    /// The word its literal begins with.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Grant::GoogleCalendar => "google-calendar",
            Grant::GoogleSend => "google-send",
            Grant::Microsoft(slot) => slot.lack_word(),
        }
    }

    const fn lets(self) -> &'static str {
        match self {
            Grant::GoogleCalendar => "write its calendar",
            Grant::GoogleSend => "send its mail",
            Grant::Microsoft(slot) => slot.lets(),
        }
    }

    /// What the owner does after the button.
    const fn then(self) -> &'static str {
        match self {
            Grant::GoogleCalendar => "press Allow on Google's page, and the box adds the event",
            Grant::GoogleSend => "press Allow on Google's page, then tap Try again to send",
            Grant::Microsoft(slot) => slot.then(),
        }
    }
}

const GOOGLE_CLIENT: &str = "google-client";

impl Lacking {
    #[must_use]
    pub fn sentence(&self) -> String {
        match self {
            Lacking::Grant { account, grant } => format!(
                "Nothing was done: {account} has not let the box {}. Tap {}, then {}.",
                grant.lets(),
                self.label(),
                grant.then()
            ),
            Lacking::GoogleClient => format!(
                "Nothing was done: the box keeps no Google client, through which every Google \
                 account signs in. Tap {}: its card asks for the client once. Then tap Try again.",
                self.label()
            ),
        }
    }

    /// What the button that begins the fix says.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Lacking::Grant { account, .. } => format!("Connect {account}"),
            Lacking::GoogleClient => "Set up Google".to_owned(),
        }
    }
}

impl fmt::Display for Lacking {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Lacking::Grant { account, grant } => write!(f, "{}:{account}", grant.as_str()),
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
        let grant = Grant::all()
            .find(|grant| grant.as_str() == word)
            .ok_or_else(refused)?;
        let account = EmailAddress::new(account).map_err(|_| refused())?;
        Ok(Lacking::Grant { account, grant })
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
        let every = Grant::all()
            .map(|grant| Lacking::Grant {
                account: account.clone(),
                grant,
            })
            .chain([Lacking::GoogleClient]);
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
        for (stored, grant) in [
            ("google-calendar:ada@example.test", Grant::GoogleCalendar),
            ("google-send:ada@example.test", Grant::GoogleSend),
            (
                "microsoft-send:ada@example.test",
                Grant::Microsoft(Slot::Smtp),
            ),
            (
                "microsoft-calendar:ada@example.test",
                Grant::Microsoft(Slot::Calendar),
            ),
        ] {
            let lack = Lacking::Grant {
                account: account.clone(),
                grant,
            };
            assert_eq!(stored.parse::<Lacking>(), Ok(lack.clone()));
            assert_eq!(lack.to_string(), stored);
        }
    }
}
