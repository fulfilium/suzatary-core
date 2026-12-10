//! A lack's fix: the box's card that gives what a tapped card lacked, performed by its tap.

use crate::secretary::acts::Act;
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::lacking::{Grant, Lacking};
use suzatary_mail::mail::slot::Slot;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unfixable {
    #[error(
        "this card lacks a sign-in with Google, which no card asks for: the account's plugin \
         table holds its sign-in"
    )]
    Retired,
}

/// The device-code consent of one slot, whose card shows a code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fix {
    pub slot: Slot,
    pub account: EmailAddress,
}

impl Fix {
    #[must_use]
    pub fn act(&self) -> Act {
        Act::Consent {
            slot: self.slot,
            account: self.account.clone(),
        }
    }
}

/// The step that gives what `lacking` names.
///
/// # Errors
/// [`Unfixable::Retired`] for a lack of the sign-in with Google, which an earlier box stored.
pub fn of(lacking: &Lacking) -> Result<Fix, Unfixable> {
    match lacking {
        Lacking::Grant {
            account,
            grant: Grant::Microsoft(slot),
        } => Ok(Fix {
            slot: *slot,
            account: account.clone(),
        }),
        Lacking::Grant {
            grant: Grant::GoogleCalendar | Grant::GoogleSend,
            ..
        }
        | Lacking::GoogleClient => Err(Unfixable::Retired),
    }
}

/// Where the page goes once the fix tap is taken: Settings, where the fix's card stands.
#[must_use]
pub fn then() -> crate::wire::inbox::FixThen {
    crate::wire::inbox::FixThen::Place {
        href: "#/settings".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ada() -> EmailAddress {
        EmailAddress::new("ada@example.test").expect("an address")
    }

    /// A Microsoft lack is fixed by its slot's consent; a lack of a sign-in with Google, which
    /// earlier boxes stored, is fixed by no card.
    #[test]
    fn a_lack_is_fixed_by_its_slots_consent_and_the_google_ones_by_none() {
        let lacks = |grant| Lacking::Grant {
            account: ada(),
            grant,
        };
        assert_eq!(
            of(&lacks(Grant::Microsoft(Slot::Smtp))),
            Ok(Fix {
                slot: Slot::Smtp,
                account: ada()
            })
        );
        for retired in [
            lacks(Grant::GoogleCalendar),
            lacks(Grant::GoogleSend),
            Lacking::GoogleClient,
        ] {
            assert_eq!(of(&retired), Err(Unfixable::Retired), "{retired}");
        }
    }
}
