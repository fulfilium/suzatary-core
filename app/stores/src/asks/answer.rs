//! What the box says of an ask it performed.

use prodrome_data::literal::codec::{Constructor, Fields, Literal as _};
use prodrome_data::literal::{ProdromeError, Value};

const DONE: Constructor = ("AnsweredDone", &[]);
const FOUND: Constructor = ("AnsweredFound", &[]);
const DECLINED: Constructor = ("AnsweredDeclined", &["reason"]);

/// How an ask ended. Two different answers to one ask are a conflict the owner reads whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// The box did what was asked.
    Done,
    /// The effect stood already when the box looked, so nothing was done.
    Found,
    /// The box would not, in its own words.
    Declined { reason: String },
}

impl Answer {
    pub(super) fn body(&self) -> (Constructor, Vec<Value>) {
        match self {
            Answer::Done => (DONE, Vec::new()),
            Answer::Found => (FOUND, Vec::new()),
            Answer::Declined { reason } => (DECLINED, vec![reason.to_value()]),
        }
    }

    /// The answer one of the `Answered` constructors says, or `None` for another constructor.
    pub(super) fn of_fields(fields: Fields<'_>) -> Option<Result<Self, ProdromeError>> {
        Some(match fields.name() {
            "AnsweredDone" => Ok(Answer::Done),
            "AnsweredFound" => Ok(Answer::Found),
            "AnsweredDeclined" => fields
                .get("reason")
                .map(|reason| Answer::Declined { reason }),
            _ => return None,
        })
    }
}
