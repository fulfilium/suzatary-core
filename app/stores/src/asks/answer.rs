//! What the box says of an ask it performed.

use prodrome_data::literal::codec::Literal;

/// How an ask ended. Two different answers to one ask are a conflict the owner reads whole.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(crate = prodrome_data)]
pub enum Answer {
    /// The box did what was asked.
    #[literal(rename = "AnsweredDone")]
    Done,
    /// The effect stood already when the box looked, so nothing was done.
    #[literal(rename = "AnsweredFound")]
    Found,
    /// The box would not, in its own words.
    #[literal(rename = "AnsweredDeclined")]
    Declined { reason: String },
}
