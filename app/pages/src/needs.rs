//! What a chain's open todos wait on, read once from a fold: the todos shown at a price other
//! than their own fulfillment, and the todos that wait. A todo of a store that declares
//! objectives has the price the box read it at under them. The waits are
//! `suzatary_plan::waits::readings`, the one owner the box's list also uses.

use std::collections::{BTreeMap, BTreeSet};

use suzatary_api::wire::{Price, Priced};
use suzatary_base::escape::string_text;
use suzatary_base::reference::{Reference, mentions};
use suzatary_plan::waits::{Reading, readings};
use suzatary_todo::wire::todo::Entry;

use crate::todoparts::{is_open, kind};
use crate::todos::{Worth, whole};

/// A todo shown at a price other than its own fulfillment.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Shifted {
    pub(crate) value: f64,
    pub(crate) why: Why,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Why {
    /// The price of an open todo upstream of it by waits.
    Raised {
        /// The todo whose own price it takes.
        by: String,
    },
    /// Its price against its store's plan, and the situations it moves.
    Priced { moves: Vec<String> },
}

impl Shifted {
    /// The worth the list shows and orders by.
    pub(crate) fn worth(&self) -> Worth {
        Worth::Value(whole(self.value))
    }
}

/// The waits among a chain's open todos, as the shown price reads them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Needs {
    shifted: BTreeMap<String, Shifted>,
    /// The situations each priced todo moves, a missed todo's included.
    moves: BTreeMap<String, Vec<String>>,
    waiting: BTreeSet<String>,
}

impl Needs {
    /// The needs of `entries`, the todos of the chain `chain`, each open todo in `prices` taken at
    /// its price. A need is a `todo:` reference to an
    /// open todo of that chain in the words a trusted record of the waiter holds: a todo named by
    /// its genesis is not read, since the tab holds no store's genesis.
    pub(crate) fn of(chain: &str, entries: &[Entry], prices: &[Priced]) -> Needs {
        let open: Vec<&Entry> = entries
            .iter()
            .filter(|e| is_open(e) && e.authored.as_ref().is_some_and(|a| kind(a) != "decision"))
            .collect();
        let index: BTreeMap<&str, usize> = open
            .iter()
            .enumerate()
            .map(|(at, e)| (e.todo.as_str(), at))
            .collect();
        let at_price: BTreeMap<&str, &Priced> =
            prices.iter().map(|p| (p.todo.as_str(), p)).collect();
        let stated: Vec<Option<&Priced>> = open
            .iter()
            .map(|e| at_price.get(e.todo.as_str()).copied())
            .collect();
        let own: Vec<Option<f64>> = stated
            .iter()
            .map(|p| match (*p)?.price {
                Price::Open { price } => Some(price),
                Price::Missed => None,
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
        let shifted = readings(&own, &waits)
            .into_iter()
            .zip(open.iter().zip(&stated))
            .filter_map(|(reading, (e, stated))| {
                let shift = match (reading, stated) {
                    (Reading::Raised { value, by }, _) => Shifted {
                        value,
                        why: Why::Raised {
                            by: open[by].todo.clone(),
                        },
                    },
                    (
                        Reading::Own,
                        Some(Priced {
                            price: Price::Open { price },
                            moves,
                            ..
                        }),
                    ) => Shifted {
                        value: *price,
                        why: Why::Priced {
                            moves: moves.clone(),
                        },
                    },
                    (Reading::Own, _) => return None,
                };
                Some((e.todo.clone(), shift))
            })
            .collect();
        let waiting = waits
            .iter()
            .map(|(waiter, _)| open[*waiter].todo.clone())
            .collect();
        let moves = prices
            .iter()
            .map(|p| (p.todo.clone(), p.moves.clone()))
            .collect();
        Needs {
            shifted,
            moves,
            waiting,
        }
    }

    /// The price `todo` is shown at where it is not its own fulfillment.
    pub(crate) fn shifted(&self, todo: &str) -> Option<&Shifted> {
        self.shifted.get(todo)
    }

    /// The situations `todo` moves, which none where it moves nothing.
    pub(crate) fn moves(&self, todo: &str) -> &[String] {
        self.moves.get(todo).map_or(&[], Vec::as_slice)
    }

    /// Whether `todo` has a need that is open.
    pub(crate) fn waits(&self, todo: &str) -> bool {
        self.waiting.contains(todo)
    }
}
