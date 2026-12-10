//! What a proposal asks the owner for, which two cards asking for the same thing share: one need
//! has one card, whichever rule asks for it and in whatever words.

use crate::secretary::acts::Act;
use crate::secretary::proposal::Proposal;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need<'a> {
    /// A secret, by its name: the secrets rule and a failing link both ask for it, each in its
    /// own words.
    Secret(&'a str),
    /// Any other proposal, by itself.
    Proposal(&'a Proposal),
}

impl Proposal {
    #[must_use]
    pub fn need(&self) -> Need<'_> {
        match self {
            Proposal::Act(Act::Secret { name, .. }) => Need::Secret(name),
            Proposal::Act(
                Act::Web { .. }
                | Act::Patch { .. }
                | Act::DriveRead { .. }
                | Act::CodingSession { .. }
                | Act::Device(_)
                | Act::Consent { .. }
                | Act::SignIn { .. }
                | Act::SignInCode { .. }
                | Act::UnlockStore { .. }
                | Act::Connect { .. }
                | Act::Disconnect { .. }
                | Act::Grant { .. }
                | Act::Erase { .. }
                | Act::Retract { .. }
                | Act::Afresh { .. }
                | Act::GoogleClient { .. }
                | Act::GoogleSignIn { .. }
                | Act::AuthCode { .. }
                | Act::CalendarEvent { .. }
                | Act::Noise { .. }
                | Act::Restore { .. },
            )
            | Proposal::Email(_)
            | Proposal::Forward(_)
            | Proposal::Changes(_)
            | Proposal::Remember { .. }
            | Proposal::Decide(_) => Need::Proposal(self),
        }
    }
}
