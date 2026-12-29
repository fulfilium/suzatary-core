use prodrome_json::FromJson;
use serde::Deserialize;
use ts_rs::TS;

/// The stream's state: none heard yet, open, open and told the chain's heads, or given up.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, FromJson, TS)]
#[serde(tag = "type")]
#[ts(rename = "StreamLink")]
pub(crate) enum Link {
    Quiet,
    Connected,
    Named { heads: Vec<String> },
    Off,
}

/// Whether the stream can vouch for what is on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Live {
    Unknown,
    On,
    Off,
}

impl Link {
    pub(crate) fn live(&self) -> Live {
        match self {
            Link::Quiet => Live::Unknown,
            Link::Connected | Link::Named { .. } => Live::On,
            Link::Off => Live::Off,
        }
    }
}
