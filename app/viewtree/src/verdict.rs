//! What a host does with an effect while its page is not the one on screen, declared by the
//! program on each effect.

use serde::Serialize;
use ts_rs::TS;

/// What a host does with one effect in one state of the page that asked for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum Verdict {
    Performs,
    /// Until the page is drawn again, then the last of its kind.
    Waits,
    Drops,
}

/// Whether the effect's answer is owed to a page that has been let go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum Owing {
    /// A program let go runs on until the answer has come.
    Answer,
    Nothing,
}

/// An effect's verdict in each state a page can be in. A page that is drawn performs every effect,
/// and a page that is gone drops every one, so neither is declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub struct Verdicts {
    /// The page is kept but not on screen.
    pub hidden: Verdict,
    /// The page is let go while something it asked for is still owed.
    pub leaving: Verdict,
    pub owing: Owing,
}
