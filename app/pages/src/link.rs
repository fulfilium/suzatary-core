//! What the tab knows of its live connection to the chain, and the words of the header's live line.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::chrome::heads_shown;

/// The stream's state: none heard yet, open, open and told the chain's heads, or given up.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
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

/// The live dot: its class and the words it carries as title and label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "LiveLine")]
pub(crate) struct Line {
    #[serde(rename = "className")]
    pub(crate) class_name: &'static str,
    pub(crate) meaning: String,
}

impl Link {
    pub(crate) fn live(&self) -> Live {
        match self {
            Link::Quiet => Live::Unknown,
            Link::Connected | Link::Named { .. } => Live::On,
            Link::Off => Live::Off,
        }
    }

    pub(crate) fn line(&self) -> Line {
        let (class_name, meaning) = match self {
            Link::Quiet => ("live", "connecting…".to_owned()),
            Link::Connected => ("live on", "live — connected to the chain".to_owned()),
            Link::Named { heads } => ("live on", format!("live — heads {}", heads_shown(heads))),
            Link::Off => ("live off", "no live updates".to_owned()),
        };
        Line {
            class_name,
            meaning,
        }
    }
}
