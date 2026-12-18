//! A lack's fix: the box's card that gives what a tapped card lacked, performed by its tap.

use crate::secretary::acts::Act;
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::lacking::Lacking;
use suzatary_mail::mail::slot::Slot;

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

/// The step that gives what `lacking` names; a lack of a sign-in with Google, which an earlier box
/// stored, has none.
#[must_use]
pub fn of(lacking: &Lacking) -> Option<Fix> {
    match lacking {
        Lacking::Consent { account, slot } => Some(Fix {
            slot: *slot,
            account: account.clone(),
        }),
        Lacking::GoogleCalendar(_) | Lacking::GoogleSend(_) | Lacking::GoogleClient => None,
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
        assert_eq!(
            of(&Lacking::Consent {
                account: ada(),
                slot: Slot::Smtp
            }),
            Some(Fix {
                slot: Slot::Smtp,
                account: ada()
            })
        );
        for retired in [
            Lacking::GoogleCalendar(ada()),
            Lacking::GoogleSend(ada()),
            Lacking::GoogleClient,
        ] {
            assert_eq!(of(&retired), None, "{retired}");
        }
    }
}
