//! Whether performing a proposal sends mail, by a match the compiler holds complete.

use crate::secretary::acts::Act;
use crate::secretary::proposal::Proposal;
use suzatary_base::refusal::Refusal;
use suzatary_google::google::Scope;
use suzatary_signatures::signatures::{Seat, Tap};

/// Whether a tap on a proposal puts mail on a wire, or gives the box the consent to.
/// The greater of two sends when either does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sending {
    /// Its tap sends no mail and grants no way to send any.
    SendsNothing,
    /// Its tap sends mail through SMTP or a provider's send API, or grants the box a way to.
    Sends,
}

impl Sending {
    #[must_use]
    pub fn of(proposal: &Proposal) -> Self {
        match proposal {
            Proposal::Email(_) | Proposal::Forward(_) => Sending::Sends,
            Proposal::Changes(_) | Proposal::Remember { .. } | Proposal::Decide(_) => {
                Sending::SendsNothing
            }
            Proposal::Act(act) => match act {
                Act::Consent { slot, .. } if slot.sends() => Sending::Sends,
                Act::GoogleSignIn { scopes, .. } => scopes
                    .iter()
                    .map(Sending::granting)
                    .max()
                    .unwrap_or(Sending::SendsNothing),
                Act::Consent { .. }
                | Act::Secret { .. }
                | Act::Web { .. }
                | Act::Patch { .. }
                | Act::DriveRead { .. }
                | Act::CodingSession { .. }
                | Act::Device(_)
                | Act::SignIn { .. }
                | Act::SignInCode { .. }
                | Act::UnlockStore { .. }
                | Act::Connect { .. }
                | Act::Disconnect { .. }
                | Act::Grant { .. }
                | Act::GoogleClient { .. }
                // A new event names no attendee, so the calendar invites nobody by mail.
                | Act::CalendarEvent { .. }
                | Act::Erase { .. }
                | Act::Retract { .. }
                | Act::Afresh { .. }
                | Act::Noise { .. }
| Act::Restore { .. } => Sending::SendsNothing,
            },
        }
    }

    /// What a grant of `scope` gives: Gmail's `gmail.modify` sends as well as reads.
    #[must_use]
    pub const fn granting(scope: Scope) -> Self {
        match scope {
            Scope::Mail => Sending::Sends,
            Scope::Calendar => Sending::SendsNothing,
        }
    }
}

/// What a refusal of an operator's perform of a card that sends says.
pub const OPERATOR_MAY_NOT_SEND: &str = "this card sends mail, and sending stays the owner's tap on his own device: \
     the operator at the box's terminal may not perform it";

impl Sending {
    /// Whether a tap from `seat` may perform a card that sends this: the operator's tap performs no
    /// card that sends, because sending stays the owner's tap on his own device.
    #[must_use]
    pub fn performed_from(self, seat: Seat) -> bool {
        match (seat, self) {
            (Seat::Operator, Sending::Sends) => false,
            (Seat::Device, Sending::Sends | Sending::SendsNothing)
            | (Seat::Operator, Sending::SendsNothing) => true,
        }
    }
}

/// Whether `tap` may perform `proposal`.
pub fn performs(tap: &Tap, proposal: &Proposal) -> Result<(), Refusal> {
    if Sending::of(proposal).performed_from(tap.seat()) {
        Ok(())
    } else {
        Err(Refusal::forbidden(OPERATOR_MAY_NOT_SEND))
    }
}
