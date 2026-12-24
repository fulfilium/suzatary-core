//! What a todo does for its goals: the edits a person asks for, and the levels a person reads.

use std::borrow::Cow;
use std::collections::BTreeSet;

use chrono::{Duration, NaiveDate};
use prodrome_data::event::TodoId;
use prodrome_data::instant::{FplError, instant_of};
use prodrome_data::level::Level;
use prodrome_fpl::fpl::Stores;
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
    let candidates = &rows[place].reading.effects;
    let mut works = Vec::with_capacity(candidates.len());
    for effects in candidates {
        let deadline = match (effects, Function::of(rows[place].spec(), at)) {
            (Effects::Due { deadline, .. }, _) => Some(instant_of(*deadline)),
            (Effects::Open { .. }, Function::Due(end)) => Some(end),
            (Effects::Open { .. }, Function::Open | Function::Parts | Function::More) => None,
        };
        let goals = if effects.situations().is_empty() {
            Vec::new()
        } else {
            let world = if candidates.len() == 1 {
                Cow::Borrowed(rows)
            } else {
                let mut world = rows.to_vec();
                world[place].reading.effects = vec![effects.clone()];
                Cow::Owned(world)
            };
            let moves = Moves::of(&world);
            let (prodrome, _) = located(&world[place]);
            let after = deadline.map(|end| end + Duration::microseconds(1));
            let left = |goal: &TodoId| match after.filter(|after| *after > at) {
                None => Ok(None),
                Some(after) => Plan::level_series_with(
                    &world,
                    (&(prodrome.clone(), goal.clone()), &BTreeSet::new()),
                    (after, after),
                    at,
                    &moves,
                    stores,
                    |prodrome, _| {
                        stores
                            .member(prodrome)
                            .map(|member| member.env.clone())
                            .unwrap_or_default()
                    },
                )
                .map(|series| series.knots.last().and_then(|knot| knot.value)),
            };
            Plan::moved_with(&world, &world[place], at, &moves, stores)?
                .into_iter()
                .map(|(goal, moved)| {
                    Ok(Does {
                        now: moved.now,
                        done: moved.done,
                        missed: moved.missed.map(Level::get),
                        left: left(&goal)?,
                        goal: goal.to_string(),
                    })
                })
                .collect::<Result<_, FplError>>()?
        };
        let work = Work {
            due: deadline.map(|end| day_text(now.zone.last_day(end))),
            goals,
        };
        if work != Work::default() {
            works.push(work);
        }
    }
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
