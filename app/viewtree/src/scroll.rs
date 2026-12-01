//! Where a program asks its page's scroll box to go.

use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Scroll {
    End,
    /// The element marked `data-field` at the top, below the sticky header.
    Top {
        field: String,
    },
    Into {
        field: String,
    },
    /// As far from the end as before this step's patches.
    Keep,
}
