//! One run a tape scripts after its trial, and what the tape says the run does.

use crate::Ask;

/// A run from the cursor the run before it left, with the outcome the tape declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// What a mailbox is asked; the account's own ask when the step names none. A source has none.
    pub ask: Option<Ask>,
    pub expect: Expect,
}

/// What a step's run does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expect {
    /// It answers this many items, or messages.
    Items(usize),
    /// It fails, and its error says these words.
    Fails(String),
}
