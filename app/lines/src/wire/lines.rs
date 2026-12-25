use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use suzatary_signatures::wire::signatures::RefusalKind;
use suzatary_skeleton::skeleton_wire;
pub use suzatary_skeleton::wire::{Frontier, Heads};
use suzatary_store::wire::store::SinceRead;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StoredObject {
    /// sha256 of the literal, rehashed by the receiver.
    pub hash: String,
    pub literal: String,
}

/// What a store answers a pull with, whole objects: what the caller lacks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ObjectsPayload {
    /// Sorted.
    pub heads: Vec<String>,
    /// Sorted: a replica drops any other store it holds.
    pub geneses: Vec<String>,
    /// Bumped whenever `geneses` changes and by nothing else (`suzatary_signatures::epoch`).
    #[ts(type = "number")]
    pub epoch: u64,
    /// Parents first.
    pub objects: Vec<StoredObject>,
    pub since: SinceRead,
    /// To name as the next `since`.
    pub frontier: Frontier,
}

/// An object's literal, or the husk of a line no key the box holds opens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "held", rename_all = "lowercase")]
pub enum Content {
    Literal { hash: String, literal: String },
    Husk { hash: String, husk: String },
}

skeleton_wire! {
    /// What a fold reads of an object without its literal.
    SkeletonNode,
    /// `GET /api/stores/lines/skeleton?since=<heads>`: the lines without literals; no erased key.
    SkeletonPayload,
    NodeHeader,
    #[ts(type = "Record<string, string>")]
    keys: BTreeMap<String, String>,
}

/// What a reading reads of the skeleton, as the tab's worker names it to the core.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
pub enum SkeletonScope {
    /// The conversations' rows, with the words held.
    Titles,
    /// The whole store.
    Whole,
    /// These conversations, each with every node its lines rest on.
    Conversations { ids: Vec<String> },
    /// These nodes, and nothing they rest on.
    Objects { names: Vec<String> },
    /// Each conversation a line naming one of these keys is in.
    Naming { keys: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "node", rename_all = "lowercase")]
pub enum NodeHeader {
    Structure {
        kind: String,
    },
    Line {
        conversation: String,
        /// By its writer's clock.
        at: String,
        kind: String,
        /// In slot order.
        keys: Vec<String>,
        step: crate::secretary::step::Step,
        /// Whose line it is: the box's lines are the spine of a conversation's order.
        writer: LineWriter,
    },
}

/// Who wrote a line, as a conversation's order reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum LineWriter {
    Box,
    Other,
}

impl LineWriter {
    /// The writer of a line written as `actor`.
    #[must_use]
    pub fn of(actor: &prodrome_data::event::Actor) -> Self {
        if crate::secretary::transcript::by_the_box(actor) {
            LineWriter::Box
        } else {
            LineWriter::Other
        }
    }

    /// Whether a line `writer` wrote is on the spine of its conversation's order.
    #[must_use]
    pub fn spine(writer: &Self) -> bool {
        match writer {
            LineWriter::Box => true,
            LineWriter::Other => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RefusedObject {
    /// `""` when the bytes were not an object.
    pub hash: String,
    pub reason: String,
    pub kind: RefusalKind,
}

/// `POST /api/objects`. The lists are always present.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReceiptPayload {
    /// Sorted.
    pub heads: Vec<String>,
    /// Parents first.
    pub adopted: Vec<String>,
    /// What makes a re-post free.
    pub already: Vec<String>,
    /// In arrival order.
    pub refused: Vec<RefusedObject>,
    pub since: SinceRead,
    /// What it held at `since` and everything adopted, with all they rest on.
    pub frontier: Frontier,
    /// The store's epoch that `adopted` and `already` are held in: rows of a later one that lack
    /// such a write have the box's word on it.
    #[ts(type = "number")]
    pub epoch: u64,
}
