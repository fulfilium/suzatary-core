//! One event of the model's stream, as the `claude` CLI's `stream_event` lines wrap it: the
//! events this box reads, and every other as [`StreamEvent::Other`].

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StreamEvent {
    ContentBlockDelta {
        delta: Delta,
    },
    /// An event this box does not read (`ping`, a message's or a block's start or stop, an error).
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Delta {
    /// Text the reply says.
    TextDelta { text: String },
    /// Thinking, a signature or a tool's input: never the reply's text.
    #[serde(other)]
    Other,
}

impl StreamEvent {
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        match self {
            StreamEvent::ContentBlockDelta {
                delta: Delta::TextDelta { text },
            } => Some(text),
            StreamEvent::ContentBlockDelta {
                delta: Delta::Other,
            }
            | StreamEvent::Other => None,
        }
    }
}
