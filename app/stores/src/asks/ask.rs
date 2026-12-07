//! What a tab asks of the box: an effect on a store the box alone holds.

use prodrome_data::event::Hash;
use prodrome_data::literal::codec::{Constructor, Fields, Literal as _};
use prodrome_data::literal::{ProdromeError, Value};
use suzatary_memory::secretary::memory::FactId;
use suzatary_triage::mail::watch::WatchId;

/// Stored after an event's head.
const FORGET: Constructor = ("AskedForget", &["fact"]);
const RETRACT: Constructor = ("AskedRetract", &["node"]);
const CANCEL_WATCH: Constructor = ("AskedCancelWatch", &["watch"]);

/// The effects a tab may ask of the box. A kind is added by a constructor of its own, never by a
/// field on one stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// Forget a fact the secretary remembered, and delete its words.
    Forget { fact: FactId },
    /// Retract a summary and every one above it, so they are asked again.
    Retract { node: Hash },
    /// Close a watch on expected mail.
    CancelWatch { watch: WatchId },
}

impl Ask {
    pub(super) fn body(&self) -> (Constructor, Vec<Value>) {
        match self {
            Ask::Forget { fact } => (FORGET, vec![fact.to_value()]),
            Ask::Retract { node } => (RETRACT, vec![node.to_value()]),
            Ask::CancelWatch { watch } => (CANCEL_WATCH, vec![watch.to_value()]),
        }
    }

    /// The ask one of the `Asked` constructors says, or `None` for another constructor.
    pub(super) fn of_fields(fields: Fields<'_>) -> Option<Result<Self, ProdromeError>> {
        Some(match fields.name() {
            "AskedForget" => fields.get("fact").map(|fact| Ask::Forget { fact }),
            "AskedRetract" => fields.get("node").map(|node| Ask::Retract { node }),
            "AskedCancelWatch" => fields.get("watch").map(|watch| Ask::CancelWatch { watch }),
            _ => return None,
        })
    }
}
