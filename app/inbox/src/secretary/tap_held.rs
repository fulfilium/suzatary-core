//! A tap the store holds that no response answers yet: what the executor reads.

use prodrome_data::event::{Actor, Hash};
use prodrome_data::literal::Datetime;

use crate::secretary::tap_answer::TapAnswer;

/// One write of a proposal's tap register that no response of its state register descends from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TapHeld {
    /// The write's name, which a retry of the post shares.
    pub name: Hash,
    pub at: Datetime,
    /// The actor the door proved for the poster.
    pub actor: Actor,
    pub answer: TapAnswer,
}
