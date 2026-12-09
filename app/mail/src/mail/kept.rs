use serde::{Deserialize, Serialize};

/// A `kept_folders` entry: a leaf, or a leaf read from another server folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Kept {
    Leaf(String),
    Renamed { leaf: String, folder: String },
}

impl Kept {
    pub(crate) fn leaf(&self) -> &String {
        match self {
            Self::Leaf(leaf) | Self::Renamed { leaf, .. } => leaf,
        }
    }

    pub(crate) fn folder(&self) -> &String {
        match self {
            Self::Leaf(leaf) => leaf,
            Self::Renamed { folder, .. } => folder,
        }
    }
}
