//! What a todo does for its goals: the edits a person asks for, and the levels a person reads.

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use prodrome_data::event::TodoId;
use prodrome_data::instant::{FplError, instant_of};
use prodrome_data::level::Level;
use prodrome_fpl::fpl::{Instant, Stores};
use prodrome_reading::groups::{Moves, Plan, located};
use prodrome_reading::work::{Function, Link};
use prodrome_todo::event::Effects;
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
    /// The level of a goal once the todo is done, and its level if the todo misses its deadline.
    Set(Link<Level>),
    /// The todo does nothing for the goal.
    Drop(TodoId),
}

/// The deadline of a todo, or none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    /// The end of the owner's day.
    Day(NaiveDate),
    Never,
}

/// What each of `todos`, which are rows of `rows`, does for its goals at `now`, by its id: one
/// reading for each candidate of its effects, so two writers that disagree are both shown, and none
/// for a todo with no goal and no deadline. The goal that rises most stands first.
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
    let mut moved = Plan::moved_with(rows, todos.iter().copied(), at, &Moves::of(rows), stores)?;
    Ok(todos
        .into_iter()
        .map(|todo| {
            let goals = moved.remove(&located(todo)).unwrap_or_default();
            let candidates = todo.reading.effects.iter().zip(goals);
            let works = candidates.map(|(effects, goals)| Work {
                due: deadline(todo, effects, at).map(|end| day_text(now.zone.last_day(end))),
                goals: by_rise(goals.into_iter().map(|(goal, moved)| Does {
                    goal: goal.to_string(),
                    now: moved.now,
                    done: moved.done,
                    missed: moved.missed.map(Level::get),
                    left: moved.left,
                })),
            });
            let works = works.filter(|work| *work != Work::default()).collect();
            (todo.key.clone(), works)
        })
        .collect())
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

fn deadline(todo: &Entry, effects: &Effects, at: Instant) -> Option<Instant> {
    match (effects, Function::of(todo.spec(), at)) {
        (Effects::Due { deadline, .. }, _) => Some(instant_of(*deadline)),
        (Effects::Open { .. }, Function::Due(end)) => Some(end),
        (Effects::Open { .. }, Function::Open | Function::Parts | Function::More) => None,
    }
}

fn by_rise(goals: impl Iterator<Item = Does>) -> Vec<Does> {
    let mut goals: Vec<Does> = goals.collect();
    let rise = |does: &Does| does.done.unwrap_or(0.0) - does.now.unwrap_or(0.0);
    goals.sort_by(|left, right| rise(right).total_cmp(&rise(left)));
    goals
}

/// The goals that a todo's effects name, in every candidate.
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
