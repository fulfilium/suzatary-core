//! One act the secretary wants performed and will not perform itself, with its reasons.

use crate::secretary::changes::Changeset;
use prodrome_data::literal::codec::Literal;
mod draft;
mod forward;
mod reasons;
mod remembering;

pub use draft::Draft;
pub use forward::{EML, Forward, Forwarded, Style};
pub use reasons::{NoReasons, Reasons};
pub use remembering::Remembering;

use suzatary_memory::secretary::memory::Replaces;
use suzatary_memory::secretary::salted_text;

/// One tap answers an email, a changeset and a credential-shaped
/// [`Act`](crate::secretary::acts::Act) alike, because a `Tap` witnesses only that the owner asked.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(crate = prodrome_data)]
pub enum Proposal {
    /// Mail to send — the whole message, so the text shown is the text sent.
    Email(Draft),
    /// A stored message to forward, around a note: the card names the original, and the tap
    /// reads it again unmasked.
    Forward(Forward),
    /// Chain acts to append as the trusted actor, against one chain; the acts are stored and the
    /// events are not, since an `Authored` built at proposal time would undo whatever moved in
    /// between.
    Changes(Changeset),
    /// An act for the box to perform, on the same tap.
    Act(crate::secretary::acts::Act),
    /// A fact to remember.
    Remember(Remembering),
    /// A decision to record, whole, as the owner's own once the owner taps it.
    Decide(suzatary_todo::decisions::Draft),
}

impl Proposal {
    /// Whether the card asks the owner for a value: a secret or a sign-in's code, which the
    /// owner's tap carries sealed to the card's key.
    #[must_use]
    pub fn takes_value(&self) -> bool {
        matches!(
            self,
            Proposal::Act(
                crate::secretary::acts::Act::Secret { .. }
                    | crate::secretary::acts::Act::SignInCode { .. }
            )
        )
    }

    /// The chain it changes the todos of.
    #[must_use]
    pub fn chain(&self) -> Option<&str> {
        match self {
            Proposal::Changes(changeset) => Some(changeset.chain()),
            Proposal::Email(_)
            | Proposal::Forward(_)
            | Proposal::Act(_)
            | Proposal::Remember(_)
            | Proposal::Decide(_) => None,
        }
    }

    /// The act, when performing it only looks.
    #[must_use]
    pub fn look(&self) -> Option<&crate::secretary::acts::Act> {
        match self {
            Proposal::Act(act) => match act.does() {
                crate::secretary::acts::Does::Looks => Some(act),
                crate::secretary::acts::Does::Changes => None,
            },
            Proposal::Email(_)
            | Proposal::Forward(_)
            | Proposal::Changes(_)
            | Proposal::Remember { .. }
            | Proposal::Decide(_) => None,
        }
    }

    /// Whether the box's own card for it is asked again in a new episode, so is its instant as
    /// well as its content.
    #[must_use]
    pub(crate) fn episodic(&self) -> bool {
        matches!(
            self,
            Proposal::Act(
                crate::secretary::acts::Act::Consent(_)
                    | crate::secretary::acts::Act::AuthCode { .. }
                    | crate::secretary::acts::Act::Grant { .. }
                    | crate::secretary::acts::Act::Secret { .. }
            )
        )
    }

    /// Whether asking this again later is a new request, for every proposer but the box
    /// ([`crate::secretary::inbox::Asked::recurs`]): an effect whose repetition does harm is its
    /// content alone, so it is never performed twice, and an act meant to recur is also its
    /// instant.
    #[must_use]
    pub fn recurs(&self) -> bool {
        use crate::secretary::acts::Act;
        match self {
            Proposal::Email(_)
            | Proposal::Forward(_)
            | Proposal::Changes(_)
            | Proposal::Remember { .. }
            | Proposal::Decide(_) => false,
            Proposal::Act(act) => match act {
                Act::Consent(_)
                | Act::Secret { .. }
                | Act::Web { .. }
                | Act::DriveRead { .. }
                | Act::SignIn { .. }
                | Act::UnlockStore { .. }
                | Act::Connect { .. }
                | Act::Disconnect { .. }
                | Act::Grant { .. }
                | Act::AuthCode { .. } => true,
                Act::Patch { .. }
                | Act::CodingSession { .. }
                | Act::Device(_)
                | Act::Noise { .. }
                | Act::Restore { .. }
                | Act::SignInCode { .. }
                | Act::CalendarEvent(_)
                | Act::Erase { .. }
                | Act::Retract { .. }
                | Act::Afresh { .. } => false,
            },
        }
    }

    /// A one-line summary for a list, never for a confirmation: the card shows every field. A
    /// bundle's words are `release`'s.
    #[must_use]
    pub fn headline(
        &self,
        words: impl Fn(&salted_text::TextName) -> crate::secretary::inbox_reading::Words,
        release: &suzatary_services::plugin::Release,
    ) -> String {
        use crate::secretary::inbox_reading::Words;
        match self {
            Proposal::Email(draft) => {
                format!("email {} — {}", draft.to.join(", "), draft.subject)
            }
            Proposal::Forward(forward) => format!(
                "forward {} to {}",
                forward.message.subject,
                forward.to.join(", ")
            ),
            Proposal::Changes(changeset) => format!(
                "{} change{} on {}: {}",
                changeset.acts().len(),
                suzatary_base::spelling::plural(changeset.acts().len(), "", "s"),
                changeset.chain(),
                changeset
                    .acts()
                    .iter()
                    .map(|act| format!("{} {}", act.word(), act.todo()))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Proposal::Act(act) => act.sentence(release),
            Proposal::Remember(Remembering {
                text,
                kind,
                replaces,
            }) => {
                let verb = match replaces {
                    Replaces::Nothing => "remember".to_owned(),
                    Replaces::Facts { from: sources } => format!("merge {sources} into one"),
                };
                match words(text) {
                    Words::Kept(fact) => format!("{verb} ({}): {fact}", kind.as_str()),
                    Words::Gone => format!("{verb} ({}): its words are deleted", kind.as_str()),
                    Words::Unread => format!("{verb} ({})", kind.as_str()),
                }
            }
            Proposal::Decide(draft) => crate::secretary::decide::sentence(draft),
        }
    }
}
