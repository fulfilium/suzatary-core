//! The triage agent's chain: read as the box reads it, and never written. The agent's writes
//! are cards in the Inbox (`suzatary_topics::secretary::filed::TriageCards`), so the chain it holds
//! is only a [`Reads`]: no append or accept exists on it.
//!
//! [`Reads`]: suzatary_store::store::Reads

use std::path::PathBuf;

use prodrome_data::policy::Untrusted;
use suzatary_record::record::ChainEvent;
use suzatary_store::store::Only;

use crate::objects::Objects;

pub type Reading = Only<Objects<ChainEvent>>;

/// The chain at `root`, read under its own `policy`.
#[must_use]
pub fn chain(root: PathBuf, policy: Untrusted) -> Reading {
    Only::new(Objects::chain(suzatary_record::record::open(root, policy)))
}
