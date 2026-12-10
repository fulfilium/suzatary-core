//! Who a sink's requests can reach, as its manifest says.

use serde::Deserialize;

/// Whom a plugin's requests can reach: its owner, or others too (a calendar invitation).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reaches {
    #[default]
    Owner,
    Others,
}
