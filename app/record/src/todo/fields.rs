//! A new todo's fields.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use prodrome_data::literal::codec::Literal;
use prodrome_term::term::Term;
use suzatary_base::refusal::Refusal;
use suzatary_base::zone::Moment;

use crate::todo::Price;

/// Everything a writer says about a new todo: `body` and `detail` as markup `build_todo` admits
/// through the door, the rest as plain text it escapes. The serde form, whose key for the price is
/// `priority`, is a verb's argument, and an `add` act's as stored before acts were literals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, Literal)]
#[literal(crate = prodrome_data)]
pub struct TodoFields {
    /// The action line.
    pub body: String,
    /// Why that price, in one sentence: the only record of the reasoning.
    pub rationale: String,
    /// The block kind, `todo` when a writer names none.
    #[serde(default = "plain_kind")]
    #[ts(as = "Option<String>", optional)]
    pub kind: String,
    /// Held for the cards that stored one; no writer reads it, and the builders write none.
    pub category: String,
    /// A cycle the todo restarts on; none for a todo the app prices by the situations it moves.
    #[serde(rename = "priority", default)]
    #[literal(rename = "priority")]
    #[ts(as = "Option<Price>", optional)]
    pub price: Option<Price>,
    /// The detail, "" for none.
    #[serde(default)]
    #[ts(as = "Option<String>", optional)]
    pub detail: String,
    /// What it is blocked on, "" for nothing.
    #[serde(default)]
    #[ts(as = "Option<String>", optional)]
    pub waiting_on: String,
}

/// The kind a todo is when its writer names none.
#[must_use]
pub fn plain_kind() -> String {
    "todo".to_owned()
}

impl TodoFields {
    /// The term a new todo `todo` is authored with at `now`: its cycle, or `Absent` where it has
    /// none.
    ///
    /// # Errors
    /// A cycle out of range.
    pub fn spec(&self, todo: &str, now: Moment) -> Result<Term, Refusal> {
        self.price.as_ref().map_or_else(
            || Ok(prodrome_term::fpl::mk_absent()),
            |price| price.term(todo, now, None),
        )
    }
}
