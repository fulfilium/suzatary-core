//! A todo's moves as a person asks for them and as they read: the edits, the deadline and the words.

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use prodrome_dag::registers::fold;
use prodrome_data::event::TodoId;
use prodrome_data::level::Likelihood;
use prodrome_data::moves::{Bound, Move, Outcome};
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::instant_of;
use prodrome_reading::fold::{content, read};
use prodrome_reading::groups::in_force as spec_in_force;
use prodrome_reading::link;
use prodrome_term::term::{KernelF, Term, TermF};
use prodrome_todo::event::Effects;
use prodrome_todo::group::{Group, Referent};
use suzatary_base::capability::Datetime;

use crate::level::Level;
use crate::record::{Authored, Entry, Node};
use crate::role::Role;
use crate::todo::Patch;

pub mod text;

/// What a person asks of one todo's moves: edits to its map, and a new deadline or none.
#[derive(Debug, Clone)]
pub struct Moving {
    pub todo: String,
    pub edits: Vec<MoveEdit>,
    pub due: Patch<Due>,
    /// Why, in a sentence; "" for none. It follows the edits in the event's note.
    pub why: String,
}

/// One change to the map of situations a todo moves.
#[derive(Debug, Clone)]
pub enum MoveEdit {
    /// The situation's move, which replaces any it has.
    Set(TodoId, Given),
    /// The situation leaves the map.
    Drop(TodoId),
}

/// The move a person gives one situation: with a deadline, also its level once the deadline has
/// passed.
#[derive(Debug, Clone, Copy)]
pub enum Given {
    Done(Move),
    ByDeadline(Outcome),
}

/// The deadline of a todo that moves situations, or none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    /// The end of the owner's day.
    Day(NaiveDate),
    Never,
}

/// The effects as lines of words, one for the deadline (an instant in UTC) where there is one
/// and one for each move.
#[must_use]
fn words(effects: &Effects) -> Vec<String> {
    match effects {
        Effects::Open { moves } => moves
            .iter()
            .map(|(situation, done)| format!("{situation}: {}", move_words(*done)))
            .collect(),
        Effects::Due { deadline, moves } => {
            std::iter::once(format!("due {}", deadline.isoformat()))
                .chain(moves.iter().map(|(situation, outcome)| {
                    format!(
                        "{situation}: {}; {} if the deadline passes",
                        move_words(outcome.done()),
                        outcome.missed().get()
                    )
                }))
                .collect()
        }
    }
}

/// What the register shows of a todo: the words of each candidate, none for a todo that moves
/// nothing and has no deadline.
#[must_use]
pub fn shown(candidates: &[Effects]) -> Vec<Vec<String>> {
    if candidates == [Effects::default()] {
        return Vec::new();
    }
    candidates.iter().map(words).collect()
}

/// What a todo moves as the rows hold it: the words of its effects where any todo of the store
/// has effects in force, else its links. In a store with no effects in force a todo moves the goals
/// whose group has it as a member, and its own course says when it is due.
#[must_use]
pub fn shown_in(
    rows: &[Entry],
    todo: &TodoId,
    at: Datetime,
    candidates: &[Effects],
) -> Vec<Vec<String>> {
    if !link::movers(rows).is_empty() {
        return shown(candidates);
    }
    let now = instant_of(at);
    let goals: Vec<String> = rows
        .iter()
        .filter(|goal| {
            Group::of_term(spec_in_force(goal.spec(), now)).is_some_and(|group| {
                group
                    .edges()
                    .iter()
                    .any(|edge| edge.member == Referent::Here(todo.clone()))
            })
        })
        .map(|goal| format!("{}: linked", goal.key.as_str()))
        .collect();
    if goals.is_empty() {
        return Vec::new();
    }
    let due = rows
        .iter()
        .find(|row| &row.key == todo)
        .and_then(|row| deadline_of(spec_in_force(row.spec(), now)))
        .map(|deadline| format!("due {}", deadline.date()));
    vec![due.into_iter().chain(goals).collect()]
}

/// The deadline that a course carries, where it has one.
fn deadline_of(course: &Term) -> Option<chrono::NaiveDateTime> {
    match course.out() {
        TermF::Kernel(KernelF::Decay { end_date, .. }) => Some(*end_date),
        TermF::Kernel(KernelF::Offset { term, .. }) => deadline_of(term),
        _ => None,
    }
}

fn move_words(done: Move) -> String {
    let bound = match done.bound {
        Bound::AtLeast { level } => format!("at least {}", level.get()),
        Bound::AtMost { level } => format!("at most {}", level.get()),
    };
    if done.likelihood == Likelihood::CERTAIN {
        bound
    } else {
        format!("{bound}, likelihood {}", done.likelihood.get())
    }
}

/// The situations that an open todo's effects name, in id order.
#[must_use]
pub fn moves_of(entry: &Entry) -> BTreeSet<TodoId> {
    entry
        .reading
        .effects
        .iter()
        .flat_map(Effects::situations)
        .cloned()
        .collect()
}

/// Every todo's effects in force at `at`: one candidate, or the candidates of a conflict.
#[must_use]
pub fn in_force(
    nodes: &[Node],
    at: Datetime,
    untrusted: &Untrusted,
) -> BTreeMap<TodoId, Vec<Effects>> {
    let now = instant_of(at);
    fold(nodes)
        .prodromes()
        .values()
        .flat_map(|prodrome| {
            prodrome.iter().map(|(todo, stream)| {
                (
                    todo.clone(),
                    read(stream, Some(now), untrusted).effects_in_force(),
                )
            })
        })
        .collect()
}

/// Why a todo cannot hold a move of a situation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unfit {
    Unknown,
    NotASituation,
    /// Its term is a measure or a group: a level written over it would erase the measure.
    Measured,
}

impl Unfit {
    /// What stops `record`, the situation's record in force, from taking a move.
    #[must_use]
    pub fn of(record: Option<&Authored>) -> Option<Unfit> {
        let Some(record) = record else {
            return Some(Unfit::Unknown);
        };
        let term = &record.payload.spec;
        if Role::of(record.payload.kind.as_str(), term) != Role::Situation {
            Some(Unfit::NotASituation)
        } else if Level::written_as(term) {
            None
        } else {
            Some(Unfit::Measured)
        }
    }

    /// The reason, to follow the situation's name.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Unfit::Unknown => "is not on the chain",
            Unfit::NotASituation => "is not a situation",
            Unfit::Measured => "has a measured term, not a level a person judged",
        }
    }
}

/// Each move whose situation can no longer take one, as a sentence: a term revised to a measure
/// after the move was written leaves it stale.
#[must_use]
pub fn stale(nodes: &[Node], at: Datetime, untrusted: &Untrusted) -> Vec<String> {
    let now = instant_of(at);
    let records: BTreeMap<TodoId, Vec<Authored>> = fold(nodes)
        .prodromes()
        .values()
        .flat_map(|prodrome| content(prodrome, now))
        .collect();
    let mut found = Vec::new();
    for (todo, candidates) in in_force(nodes, at, untrusted) {
        let situations: BTreeSet<&TodoId> =
            candidates.iter().flat_map(Effects::situations).collect();
        for situation in situations {
            let record = records.get(situation).and_then(|held| held.first());
            if let Some(unfit) = Unfit::of(record) {
                found.push(format!("{todo} moves {situation}, which {}", unfit.words()));
            }
        }
    }
    found
}
