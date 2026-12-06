//! What the owner asked of a card by tapping it: perform it, say no, or drop its coding session.
//!
//! A tap is a change of the inbox that rests on the heads of the proposal the page drew, so the
//! signature covers the card that was shown. It carries no outcome: an outcome is a response the
//! box writes.

use prodrome_data::literal::codec::{Constructor, Fields};
use prodrome_data::literal::{ProdromeError, Value};

use prodrome_data::literal::codec::Literal as _;

/// Stored after an event's head.
pub(crate) const TAPPED: Constructor = ("Tapped", &["note", "always"]);
pub(crate) const TAPPED_DISMISS: Constructor = ("TappedDismiss", &["reason"]);
pub(crate) const TAPPED_DROP: Constructor = ("TappedDrop", &["reason"]);
pub(crate) const TAPPED_CHECKED: Constructor = ("TappedChecked", &[]);

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum TapAnswer {
    /// Perform the card.
    Perform {
        /// The owner's words for the act, `""` for none.
        note: String,
        /// Whether the owner wants the box to do the same unasked next time.
        always: bool,
    },
    /// Say no, in the owner's words.
    Dismiss { reason: String },
    /// End the card's coding session, in the owner's words.
    Drop { reason: String },
    /// Say that Sent was checked for a send that may have gone, which is never sent again.
    Check,
}

impl TapAnswer {
    pub(crate) fn body(&self) -> (Constructor, Vec<Value>) {
        match self {
            TapAnswer::Perform { note, always } => {
                (TAPPED, vec![note.to_value(), always.to_value()])
            }
            TapAnswer::Dismiss { reason } => (TAPPED_DISMISS, vec![reason.to_value()]),
            TapAnswer::Drop { reason } => (TAPPED_DROP, vec![reason.to_value()]),
            TapAnswer::Check => (TAPPED_CHECKED, Vec::new()),
        }
    }

    /// The answer one of [`TAPPED`], [`TAPPED_DISMISS`] and [`TAPPED_DROP`] says.
    pub(crate) fn of_fields(fields: Fields<'_>) -> Result<Self, ProdromeError> {
        match fields.name() {
            "Tapped" => Ok(TapAnswer::Perform {
                note: fields.get("note")?,
                always: fields.get("always")?,
            }),
            "TappedDismiss" => Ok(TapAnswer::Dismiss {
                reason: fields.get("reason")?,
            }),
            "TappedChecked" => Ok(TapAnswer::Check),
            "TappedDrop" => Ok(TapAnswer::Drop {
                reason: fields.get("reason")?,
            }),
            other => Err(prodrome_data::literal::codec::no_arm("TapAnswer", other)),
        }
    }
}
