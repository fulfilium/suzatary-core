//! What a todo does for its goals: the edits a person asks for, and the levels a person reads.

use std::collections::BTreeSet;

use chrono::NaiveDate;
use prodrome_data::event::TodoId;
use prodrome_data::instant::{FplError, instant_of};
use prodrome_data::level::Level;
use prodrome_fpl::fpl::Stores;
use prodrome_reading::groups::{Moves, Plan};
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

/// What `todo` does for its goals at `now`, one reading for each candidate of its effects: two
/// writers that disagree are both shown. Empty for a todo with no goal and no deadline.
///
/// # Errors
/// What the plan refuses.
pub fn shown(
    rows: &[Entry],
    todo: &TodoId,
    now: Moment,
    stores: &Stores,
) -> Result<Vec<Work>, FplError> {
    let at = instant_of(now.at);
    let Some(place) = rows.iter().position(|row| row.key == *todo) else {
        return Ok(Vec::new());
    };
    let row = &rows[place];
    let moved = Plan::moved_with(rows, [row], at, &Moves::of(rows), stores)?;
    let works = row
        .reading
        .effects
        .iter()
        .zip(moved.into_values().flatten())
        .map(|(effects, goals)| {
            let deadline = match (effects, Function::of(row.spec(), at)) {
                (Effects::Due { deadline, .. }, _) => Some(instant_of(*deadline)),
                (Effects::Open { .. }, Function::Due(end)) => Some(end),
                (Effects::Open { .. }, Function::Open | Function::Parts | Function::More) => None,
            };
            Work {
                due: deadline.map(|end| day_text(now.zone.last_day(end))),
                goals: goals
                    .into_iter()
                    .map(|(goal, moved)| Does {
                        now: moved.now,
                        done: moved.done,
                        missed: moved.missed.map(Level::get),
                        left: moved.left,
                        goal: goal.to_string(),
                    })
                    .collect(),
            }
        })
        .filter(|work| *work != Work::default())
        .collect();
    Ok(works)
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
