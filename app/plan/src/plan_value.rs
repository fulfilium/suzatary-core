//! The move of a store to the Prodrome's plan value, form C (`docs/OBJECTIVES-PLAN-2026-12-09.md`,
//! stage 7): the three counts of the trees that the move changes, and the translation of each
//! todo's priority or deadline into the leaf of its own state under an offset.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::Hash;
use prodrome_fpl::plan::translate;
use prodrome_term::term::{Closed, KernelF, Term, TermF};
use suzatary_base::capability::Datetime;
use suzatary_base::refusal::Refusal;
use suzatary_record::record::{Authored, Entry, TodoEvent, is_absent};
use suzatary_todo::authoring::{Composed, respecified};
use suzatary_todo::shown::open;

use crate::objectives::Grown;

/// Why a revision of the translation says it was written.
const NOTE: &str = "own state under an offset (plan value, form C)";

/// What the move changes in the trees of one store, or in the trees of an instance when added.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// Plan trees in which a reference to a todo of the store stands under a mean. A done todo
    /// reads 1 in the new plan and was left out of the old one, so the tree's value changes.
    pub done_under_mean: usize,
    /// Plan trees in which a todo of the tree holds a reference under the gate of a `Gate`. Doing
    /// such a todo can lower the tree's value, and the price's bounds do not hold for it.
    pub todo_under_gate: usize,
    /// Todos at a leaf of a plan tree whose own term is neither a priority nor a deadline, and is
    /// not yet in the new form, so the translation leaves it as it is.
    pub untranslated_prices: usize,
}

impl std::ops::Add for Counts {
    type Output = Counts;

    fn add(self, other: Counts) -> Counts {
        Counts {
            done_under_mean: self.done_under_mean + other.done_under_mean,
            todo_under_gate: self.todo_under_gate + other.todo_under_gate,
            untranslated_prices: self.untranslated_prices + other.untranslated_prices,
        }
    }
}

/// A todo's own term as the translation reads it.
enum Form {
    /// The todo has no term of its own: a group of other todos.
    Nothing,
    /// A priority or a deadline in the old form, and what it becomes.
    Old(Closed),
    /// A priority or a deadline already under its offset.
    New,
    /// Any other term: a cycle, a drawn curve, a call, a hand-written term.
    Other,
}

impl Form {
    fn of(own: &Term) -> Form {
        if is_absent(own) {
            return Form::Nothing;
        }
        let Some(closed) = Closed::of(own) else {
            return Form::Other;
        };
        match translate(&closed) {
            Some(moved) => Form::Old(moved),
            None if under_offset(&closed) => Form::New,
            None => Form::Other,
        }
    }
}

/// Whether `term` is `Offset(δ, Flat(0))` or `Offset(δ, Decay(s, 0, …))`, the shapes `translate`
/// writes.
fn under_offset(term: &Closed) -> bool {
    let KernelF::Offset { term, .. } = term.out() else {
        return false;
    };
    match term.out() {
        KernelF::Flat { value: bottom } | KernelF::Decay { end: bottom, .. } => {
            bottom.total_cmp(&0.0).is_eq()
        }
        _ => false,
    }
}

/// The counts for the store whose todos are `entries` with `records`; all 0 where it has no root.
#[must_use]
pub fn counts(entries: &[Entry], records: &BTreeMap<Hash, &Authored>) -> Counts {
    let open = open(entries, records);
    let Some(grown) = Grown::of(&open) else {
        return Counts::default();
    };
    let held: BTreeSet<&str> = entries.iter().map(|entry| entry.key.as_str()).collect();
    let in_tree = |key: &str| grown.objectives.contains(key) || grown.labels.contains_key(key);
    let tree: Vec<&Authored> = open
        .iter()
        .filter(|(entry, _)| in_tree(entry.key.as_str()))
        .map(|(_, record)| *record)
        .collect();
    Counts {
        done_under_mean: usize::from(grown.labels.keys().any(|leaf| held.contains(leaf))),
        todo_under_gate: usize::from(
            tree.iter()
                .any(|record| gate_names_todo(&record.payload.spec)),
        ),
        untranslated_prices: open
            .iter()
            .filter(|(entry, _)| grown.labels.contains_key(entry.key.as_str()))
            .filter(|(_, record)| {
                matches!(
                    Form::of(&Composed::of(&record.payload.spec).own),
                    Form::Other
                )
            })
            .count(),
    }
}

/// The revisions that put each open todo's priority or deadline under its offset, written at `at`
/// by `actor`. A todo that an agent wrote and the owner has not confirmed is left out, since a
/// trusted revision would confirm it; the next run takes it once it is confirmed.
///
/// # Errors
/// A revision the record's constructor refuses.
pub fn translations(
    entries: &[Entry],
    records: &BTreeMap<Hash, &Authored>,
    at: Datetime,
    actor: &str,
) -> Result<Vec<TodoEvent>, Refusal> {
    open(entries, records)
        .into_iter()
        .filter(|(entry, _)| !entry.confidence.is_provisional())
        .filter_map(|(_, record)| {
            let composed = Composed::of(&record.payload.spec);
            let Form::Old(moved) = Form::of(&composed.own) else {
                return None;
            };
            let composed = Composed {
                own: moved.term(),
                ..composed
            };
            Some(respecified(record, composed.spec(), at, actor, NOTE))
        })
        .collect()
}

/// Whether `term` holds a `Gate` with a reference to a todo inside its gate.
fn gate_names_todo(term: &Term) -> bool {
    let here = matches!(
        term.out(),
        TermF::Kernel(KernelF::Gate { gate, .. }) if names_todo(gate)
    );
    here || term.out().children().into_iter().any(gate_names_todo)
}

fn names_todo(term: &Term) -> bool {
    matches!(term.out(), TermF::Ref { .. }) || term.out().children().into_iter().any(names_todo)
}
