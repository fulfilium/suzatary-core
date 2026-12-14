//! One instant of a store's history, read from the list at that instant. It prices nothing.

use serde::Serialize;
use suzatary_base::chains::ChainName;
use suzatary_todo::shown::Priority;

use crate::listed::{Listed, Urgency, Values, todos};

/// The list at one instant: the values of the groups, and the open rows by price.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Frame {
    /// The instant, an ISO 8601 instant.
    pub at: String,
    pub stores: Vec<Values>,
    /// The open rows that are no group, in the list's order.
    pub open: Vec<Ranked>,
}

/// An open row's place in the list, with the price its own term gives it at that instant, which
/// orders the list where the store holds no situation.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ranked {
    pub chain: ChainName,
    pub id: String,
    pub reading: Urgency,
    pub priority: Priority,
}

/// The frame of `listed` at `at`, of the store `only` names or of every store.
#[must_use]
pub fn frame(at: String, listed: &Listed, only: Option<&str>) -> Frame {
    let of_store = |chain: &ChainName| only.is_none_or(|name| chain.as_str() == name);
    let rows: Vec<_> = listed
        .rows
        .iter()
        .filter(|row| of_store(&row.chain))
        .cloned()
        .collect();
    Frame {
        at,
        stores: listed
            .values
            .iter()
            .filter(|values| of_store(&values.chain))
            .cloned()
            .collect(),
        open: todos(&rows)
            .map(|row| Ranked {
                chain: row.chain.clone(),
                id: row.row.id.clone(),
                reading: row.reading.clone(),
                priority: row.row.priority.clone(),
            })
            .collect(),
    }
}
