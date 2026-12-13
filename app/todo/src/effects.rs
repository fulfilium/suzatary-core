//! A todo's moves: the effects register as it is read, as a person's edit changes it, and in words.

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use prodrome_dag::registers::fold;
use prodrome_data::event::TodoId;
use prodrome_data::level::Likelihood;
use prodrome_data::moves::{Bound, Move, Outcome};
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::instant_of;
use prodrome_reading::fold::read;
use prodrome_todo::event::Effects;
use suzatary_base::capability::Datetime;
use suzatary_record::level::Level;
use suzatary_record::record::{Authored, Node};
use suzatary_record::role::Role;
use suzatary_record::todo::Patch;
use suzatary_signatures::believed::records;

/// What a person asks of one todo's moves: edits to its map, and a new deadline or none.
#[derive(Debug, Clone)]
pub struct Moving {
    pub todo: String,
    pub edits: Vec<MoveEdit>,
    pub due: Patch<Due>,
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

impl MoveEdit {
    /// The edit as the note of its write names it.
    #[must_use]
    pub fn said(&self) -> String {
        match self {
            MoveEdit::Set(situation, _) => format!("+{situation}"),
            MoveEdit::Drop(situation) => format!("-{situation}"),
        }
    }
}

/// The effects as lines of words, one for the deadline (an instant in UTC) where there is one
/// and one for each move.
#[must_use]
pub fn words(effects: &Effects) -> Vec<String> {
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

/// Each move whose situation can no longer take one, as a sentence: a term revised to a measure
/// after the move was written leaves it stale.
#[must_use]
pub fn stale(nodes: &[Node], at: Datetime, untrusted: &Untrusted) -> Vec<String> {
    let records = records(nodes, at);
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
