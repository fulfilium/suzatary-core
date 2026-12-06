//! What a chain's open todos wait on, read once from a fold: the todos whose shown price a
//! waiter raises, and the todos that wait. The price itself is `suzatary_plan::waits::readings`,
//! the one owner the box's list also uses.

use std::collections::{BTreeMap, BTreeSet};

use suzatary_base::escape::string_text;
use suzatary_base::reference::{Reference, mentions};
use suzatary_plan::waits::{Reading, readings};
use suzatary_todo::wire::todo::Entry;

use crate::todoparts::{Standing, is_open, kind};
use crate::todos::{Worth, whole};

/// A todo shown at the price of an open todo upstream of it by waits.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Raise {
    pub(crate) value: f64,
    /// The todo whose own price it takes.
    pub(crate) by: String,
}

impl Raise {
    /// The worth the list shows and orders by.
    pub(crate) fn worth(&self) -> Worth {
        Worth::Value(whole(self.value))
    }
}

/// The waits among a chain's open todos, as the shown price reads them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Needs {
    raised: BTreeMap<String, Raise>,
    waiting: BTreeSet<String>,
}

impl Needs {
    /// The needs of `entries`, the todos of the chain `chain`. A need is a `todo:` reference to an
    /// open todo of that chain in the words a trusted record of the waiter holds: a todo named by
    /// its genesis is not read, since the tab holds no store's genesis.
    pub(crate) fn of(chain: &str, entries: &[Entry]) -> Needs {
        let open: Vec<&Entry> = entries
            .iter()
            .filter(|e| is_open(e) && e.authored.as_ref().is_some_and(|a| kind(a) != "decision"))
            .collect();
        let index: BTreeMap<&str, usize> = open
            .iter()
            .enumerate()
            .map(|(at, e)| (e.todo.as_str(), at))
            .collect();
        let own: Vec<Option<f64>> = open
            .iter()
            .map(|e| match Standing::of_entry(e) {
                Standing::Value(v) => Some(v),
                Standing::Absent | Standing::OnLoop(_) | Standing::Unlinked(_) => None,
            })
            .collect();
        let waits: Vec<(usize, usize)> = open
            .iter()
            .enumerate()
            .filter(|(_, e)| !e.unconfirmed)
            .flat_map(|(waiter, e)| {
                let records: Vec<_> = if e.candidates.is_empty() {
                    e.authored.iter().collect()
                } else {
                    e.candidates.iter().collect()
                };
                records
                    .into_iter()
                    .flat_map(|a| mentions(&string_text(&a.waiting_on)))
                    .filter_map(|mention| match mention {
                        Reference::Todo(todo) if todo.chain.as_str() == chain => index
                            .get(todo.id.as_str())
                            .map(|blocker| (waiter, *blocker)),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        let raised = readings(&own, &waits)
            .into_iter()
            .zip(&open)
            .filter_map(|(reading, e)| match reading {
                Reading::Own => None,
                Reading::Raised { value, by } => Some((
                    e.todo.clone(),
                    Raise {
                        value,
                        by: open[by].todo.clone(),
                    },
                )),
            })
            .collect();
        let waiting = waits
            .iter()
            .map(|(waiter, _)| open[*waiter].todo.clone())
            .collect();
        Needs { raised, waiting }
    }

    /// The price that raises `todo`, where one does.
    pub(crate) fn raise(&self, todo: &str) -> Option<&Raise> {
        self.raised.get(todo)
    }

    /// Whether `todo` has a need that is open.
    pub(crate) fn waits(&self, todo: &str) -> bool {
        self.waiting.contains(todo)
    }
}
