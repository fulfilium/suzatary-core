//! What a todo does for its goals: the edits a person asks for, and the levels a person reads.

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use prodrome_data::event::TodoId;
use prodrome_data::instant::{FplError, instant_of};
use prodrome_fpl::fpl::{Instant, Stores};
use prodrome_reading::course::{Course, courses};
use prodrome_reading::groups::{Plan, located};
use prodrome_reading::work::Link;
use suzatary_base::day::day_text;
use suzatary_base::zone::Moment;

use crate::record::Entry;
use crate::todo::Patch;
use crate::wire::{Does, Work};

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

/// One change to what a todo does for its goals.
#[derive(Debug, Clone, PartialEq)]
pub enum MoveEdit {
    /// The levels of a goal: now, with the todo done, and once the todo has missed its deadline.
    Set(Link),
    /// The todo does nothing for the goal, which keeps its level.
    Drop(TodoId),
}

/// The deadline of a todo, or none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    /// The end of the owner's day.
    Day(NaiveDate),
    Never,
}

/// What each of `todos`, which are rows of `rows`, does for its goals at `now`, by its id, and none
/// for a todo with no goal and no deadline. Where two writers left the todo two deadlines, there is
/// one reading for each. The goal that rises most stands first.
///
/// # Errors
/// What the plan refuses.
pub fn shown<'a>(
    rows: &[Entry],
    todos: impl IntoIterator<Item = &'a Entry>,
    now: Moment,
    stores: &Stores,
) -> Result<BTreeMap<TodoId, Vec<Work>>, FplError> {
    let at = instant_of(now.at);
    let todos: Vec<&Entry> = todos.into_iter().collect();
    let mut moved = Plan::moved_with(rows, todos.iter().copied(), at, stores)?;
    Ok(todos
        .into_iter()
        .map(|todo| {
            let goals = moved.remove(&located(todo)).unwrap_or_default();
            let work = |ahead: Ahead, due: Option<String>| Work {
                due,
                goals: by_rise(goals.iter().map(|(goal, moved)| Does {
                    goal: goal.to_string(),
                    now: moved.now,
                    done: moved.done,
                    missed: match ahead {
                        Ahead::Open => moved.missed,
                        Ahead::Passed => None,
                    },
                })),
            };
            let ends = ends(todo, stores);
            let works = match ends.is_empty() {
                true => vec![work(Ahead::Open, None)],
                false => ends
                    .into_iter()
                    .map(|end| {
                        let ahead = if end > at { Ahead::Open } else { Ahead::Passed };
                        work(ahead, Some(day_text(now.zone.last_day(end))))
                    })
                    .collect(),
            };
            let works = works.into_iter().filter(|work| *work != Work::default());
            (todo.key.clone(), works.collect())
        })
        .collect())
}

/// Whether the deadline of a todo can still be missed. A todo with no deadline that recurs can.
#[derive(Clone, Copy)]
enum Ahead {
    Open,
    Passed,
}

/// The deadlines of `todo`, each once: one, none, or one for each writer that disagrees.
#[must_use]
pub fn ends(todo: &Entry, stores: &Stores) -> BTreeSet<Instant> {
    courses(todo, stores)
        .into_iter()
        .filter_map(|course| match course {
            Course::Due(due) => Some(due.end),
            Course::Recurs { .. } => None,
        })
        .collect()
}

/// What the one todo `id` of `rows` does for its goals at `now`, as [`shown`] says it.
///
/// # Errors
/// What the plan refuses.
pub fn shown_of(
    rows: &[Entry],
    id: &TodoId,
    now: Moment,
    stores: &Stores,
) -> Result<Vec<Work>, FplError> {
    let todo = rows.iter().filter(|row| row.key == *id);
    Ok(shown(rows, todo, now, stores)?
        .into_values()
        .flatten()
        .collect())
}

fn by_rise(goals: impl Iterator<Item = Does>) -> Vec<Does> {
    let mut goals: Vec<Does> = goals.collect();
    let rise = |does: &Does| does.done.unwrap_or(0.0) - does.now.unwrap_or(0.0);
    goals.sort_by(|left, right| rise(right).total_cmp(&rise(left)));
    goals
}

/// The goals that the todo holds down while it is open, in every candidate.
#[must_use]
pub fn moves_of(entry: &Entry) -> BTreeSet<TodoId> {
    entry
        .reading
        .holds_down()
        .map(|(goal, _)| goal.clone())
        .collect()
}
