//! What a host answers a program's question with: a body, as text that crosses beside the input,
//! or a refusal.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The JSON text of an answer's body, in UTF-8, parsed once by the program that reads it.
#[derive(Debug, Clone, PartialEq, Eq, TS)]
#[ts(type = "Uint8Array")]
pub struct Text(Vec<u8>);

impl Text {
    /// A text the host handed over beside its input (`Hosted::reply`).
    #[must_use]
    pub fn of(text: Vec<u8>) -> Self {
        Text(text)
    }

    /// The text, in UTF-8.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// `value` printed, as the host prints a value it made.
    ///
    /// # Panics
    /// `value` does not print as JSON, as a map with keys that are not strings.
    #[must_use]
    pub fn printed(value: &impl Serialize) -> Self {
        Text(serde_json::to_vec(value).expect("an answer prints as JSON"))
    }
}

/// An answer's body lies beside the printed input (`Hosted::reply`), never inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Beside {}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(concrete(B = Text))]
pub enum Answer<B = Text> {
    Done {
        body: B,
    },
    Refused {
        /// 0 when no answer came.
        status: u16,
        words: String,
    },
}
