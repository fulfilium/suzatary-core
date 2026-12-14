//! What a chain's open todos wait on, read once from a fold, and how a store that prices lists
//! each open action: at its price, at the price of a todo that waits on it, missed, or at no price.
//! It is the reading `suzatary_plan::listed` gives each row of `suzatary todos open`, so the page
//! and the terminal order one list by one number. The waits are `suzatary_plan::waits::readings`,
//! the one owner the box's list also uses.

use std::collections::{BTreeMap, BTreeSet};

use suzatary_api::wire::{Price, Priced};
use suzatary_base::escape::string_text;
use suzatary_base::reference::{Reference, mentions};
use suzatary_plan::waits::{Reading, readings};
use suzatary_record::role::SITUATION;
use suzatary_todo::wire::todo::Entry;

use crate::groups::Groups;
use crate::todoparts::{is_open, kind};

/// How a store that prices lists one open action (`suzatary_plan::listed::Urgency`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Listed {
    /// Its price against its store's plan, and the situations it moves, in id order.
    Priced { price: f64, moves: Vec<String> },
    /// The own price of `by`, an open todo upstream of it by waits that is more urgent.
    Raised { price: f64, by: String },
    /// Its deadline has passed, so no plan can do it and no price orders it.
    Missed { moves: Vec<String> },
    /// It moves no situation, so it has no price.
    Unpriced,
}

impl Listed {
    /// The number the list shows and orders by; none stands below every number.
    pub(crate) fn price(&self) -> Option<f64> {
        match self {
            Listed::Priced { price, .. } | Listed::Raised { price, .. } => Some(*price),
            Listed::Missed { .. } | Listed::Unpriced => None,
        }
    }
}

/// The waits among a chain's open todos, as the shown price reads them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Needs {
    listed: BTreeMap<String, Listed>,
    /// The situations each priced todo moves, a missed todo's included.
    moves: BTreeMap<String, Vec<String>>,
    waiting: BTreeSet<String>,
}

impl Needs {
    /// The needs of `entries`, the todos of the chain `chain` whose open groups are `groups`, each
    /// open todo in `prices` taken at its price. A need is a `todo:` reference to an
    /// open todo of that chain in the words a trusted record of the waiter holds: a todo named by
    /// its genesis is not read, since the tab holds no store's genesis.
    pub(crate) fn of(chain: &str, entries: &[Entry], groups: &Groups, prices: &[Priced]) -> Needs {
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
        // A store that sends no price has no plan, and its todos stand at their own fulfillment.
        let listed = if prices.is_empty() {
            BTreeMap::new()
        } else {
            readings(&own, &waits)
                .into_iter()
                .zip(open.iter().zip(&stated))
                .filter(|(_, (e, _))| {
                    !groups.holds(&e.todo)
                        && e.authored.as_ref().is_some_and(|a| kind(a) != SITUATION)
                })
                .map(|(reading, (e, stated))| {
                    let listed = match (reading, stated) {
                        (Reading::Raised { value, by }, _) => Listed::Raised {
                            price: value,
                            by: open[by].todo.clone(),
                        },
                        (Reading::Own, Some(Priced { price, moves, .. })) => match price {
                            Price::Open { price } => Listed::Priced {
                                price: *price,
                                moves: moves.clone(),
                            },
                            Price::Missed => Listed::Missed {
                                moves: moves.clone(),
                            },
                        },
                        (Reading::Own, None) => Listed::Unpriced,
                    };
                    (e.todo.clone(), listed)
                })
                .collect()
        };
        let waiting = waits
            .iter()
            .map(|(waiter, _)| open[*waiter].todo.clone())
            .collect();
        let moves = prices
            .iter()
            .map(|p| (p.todo.clone(), p.moves.clone()))
            .collect();
        Needs {
            listed,
            moves,
            waiting,
        }
    }

    /// How the list reads `todo`, an open action of a store that prices; none in a store that
    /// does not, where a todo stands at its own fulfillment, and none for a situation or a group.
    pub(crate) fn listed(&self, todo: &str) -> Option<&Listed> {
        self.listed.get(todo)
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
