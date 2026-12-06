//! The runs a tape scripts after its trial, and what the tape says of its first run.

use std::num::NonZeroUsize;
use std::sync::Arc;

use crate::{Ask, World};

/// A run from the cursor the run before it left, in the world the tape has by then, with the
/// outcome the tape declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// What a mailbox is asked; the account's own ask when the step names none. A source has none.
    pub ask: Option<Ask>,
    pub expect: Expect,
    /// The tape's world with the changes of this step and every step before it.
    pub world: Arc<World>,
}

/// What a step's run does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expect {
    /// It answers, whatever the count.
    Answers,
    /// It answers this many items, or messages.
    Items(usize),
    /// It answers at most this many: the bound a plugin's own window puts on a run.
    Window(NonZeroUsize),
    /// It fails, and its error says these words.
    Fails(String),
}

/// What the tape says of its first run, the one from no cursor that the trial repeats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opening {
    /// It answers, and the tape claims a fixpoint at this place.
    Answers(Fixpoint),
    /// It fails, and its error says these words.
    Fails(String),
}

/// Where a run from its own cursor learns nothing the runs before it did not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fixpoint {
    /// After the first run: it lists the whole world.
    First,
    /// After the last run the tape scripts: the first run stops part-way, and later runs finish
    /// the listing.
    Last,
}
