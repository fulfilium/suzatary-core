//! A folder a plugin account keeps: searchable and never queued, such as the sent mail.

use serde::{Deserialize, Serialize};

/// One `kept_folders` entry: a leaf, read from the server folder of the same name or from another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Kept {
    Leaf(String),
    /// `{ leaf = "Sent", folder = "Sent Items" }`: the mail of the server's `Sent Items` lands in
    /// the leaf `Sent`, where the account's history of a renamed sent folder already is.
    Renamed {
        leaf: String,
        folder: String,
    },
}

impl Kept {
    /// The maildir leaf the mail lands in.
    #[must_use]
    pub fn leaf(&self) -> &String {
        match self {
            Self::Leaf(leaf) | Self::Renamed { leaf, .. } => leaf,
        }
    }

    /// The server folder it is read from.
    #[must_use]
    pub fn folder(&self) -> &String {
        match self {
            Self::Leaf(leaf) => leaf,
            Self::Renamed { folder, .. } => folder,
        }
    }
}
