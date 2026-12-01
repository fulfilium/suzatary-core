//! What a pull asks of the replica it drives, and one answer of the box as a pull reads it.

use std::collections::BTreeSet;
use std::fmt::Display;

use prodrome_data::event::Hash;

/// The frontier a pull names as `since`: nothing yet, or the digest the box last named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Since {
    Nothing,
    Named(Hash),
}

impl Since {
    #[must_use]
    pub fn of(digest: Option<&Hash>) -> Self {
        digest.map_or(Since::Nothing, |d| Since::Named(d.clone()))
    }
}

/// One answer of the box, read once at the edge: what the pull reads of it beside what the
/// replica takes.
#[derive(Debug, Clone)]
pub struct Piece<A> {
    pub answer: A,
    pub epoch: u64,
    /// What the box holds behind this piece; 0 ends a pull.
    pub rest: u64,
    /// The bytes the box says the whole pull holds, and those this piece holds: a bar's.
    pub size: u64,
    pub weight: u64,
    pub heads: BTreeSet<Hash>,
}

/// A replica a pull drives. Every move answers a `Step`: the frame the device keeps and what the
/// move changed for a reader.
pub trait Pulled {
    type Answer;
    type Step;
    /// Why an answer does not read at the replica's schema.
    type Refused: Display;

    fn since(&self) -> Since;
    /// The heads of what is held, landed and not.
    fn heads(&self) -> BTreeSet<Hash>;
    /// How many times what is held started over: a later one read from the log is another tab's.
    fn generation(&self) -> u64;
    /// Whether the box's heads name a node what is held does not read.
    fn behind(&self, heads: &BTreeSet<Hash>) -> bool;
    /// Whether `epoch` is later than any word either row heard: what is held starts over.
    fn overtaken(&self, epoch: u64) -> bool;
    /// Whether `epoch` is earlier than the word held: the box lost its state.
    fn went_back(&self, epoch: u64) -> bool;
    /// Whether what is held holds everything a row a pull of this kind can leave holds.
    fn closed(&self) -> bool;
    /// The answer kept as a piece beside the landed row, heard at `fetched_at`.
    ///
    /// # Errors
    /// Where the answer does not read; the replica holds what it held.
    fn piece(&mut self, answer: Self::Answer, fetched_at: u64)
    -> Result<Self::Step, Self::Refused>;
    fn land(&mut self) -> Self::Step;
    fn start_over(&mut self) -> Self::Step;
}
