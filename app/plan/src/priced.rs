//! The price of each open todo of a store: the Prodrome's `groups::Plan` read with the moves that
//! the todos state and against the plan as it is (`docs/SITUATIONS-PLAN-2026-12-12.md`, section 4).
//! The situations are the todos whose record's role says so; every other open todo is an action,
//! priced by the situations it moves.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::{Hash, TodoId};
use prodrome_data::instant::instant_of;
use prodrome_fpl::fpl::{Env, Instant, Member, Stores};
use prodrome_reading::groups::{Groups, Moves, Plan, Root, located};
use prodrome_todo::event::Effects;
use suzatary_record::record::{Authored, Entry};
use suzatary_record::role::Role;

/// An open todo that moves a situation: what it costs, and the situations its effects name, in id
/// order.
#[derive(Debug, Clone, PartialEq)]
pub struct Priced {
    pub price: Price,
    pub moves: BTreeSet<TodoId>,
}

/// What doing a todo gains.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Price {
    /// Low is urgent.
    Open(f64),
    /// Its deadline has passed, so no plan can do it and no price orders it.
    Missed,
}

/// The plan of `entries`, read at `now` against `env`, with the situations the todos' records name
/// as the moves' targets. A store with no one root has none, and neither has one the library refuses; its groups are built from terms
/// that `Group::new` checked, so none does.
#[must_use]
pub fn plan(
    entries: &[Entry],
    records: &BTreeMap<Hash, &Authored>,
    env: &Env,
    now: Instant,
) -> Option<Plan> {
    let (home, _) = located(entries.first()?);
    let moves: Moves = entries
        .iter()
        .filter(|entry| {
            entry
                .content()
                .first()
                .and_then(|name| records.get(name))
                .is_some_and(|record| record.payload.role() == Role::Situation)
        })
        .map(located)
        .collect();
    let stores = Stores::new().with(
        home.clone(),
        Member {
            env: env.clone(),
            ..Member::default()
        },
    );
    let Root::One(root) = Groups::read(entries, now, &stores).root(&home) else {
        return None;
    };
    Plan::read_with(entries, &(home, root), now, &moves, &stores).ok()
}

/// The price of each open todo of `entries` that moves a situation, read at `now` against `env`.
/// A todo whose effects name no situation has no entry, and a store without a root has none.
#[must_use]
pub fn prices(
    entries: &[Entry],
    records: &BTreeMap<Hash, &Authored>,
    env: &Env,
    now: Instant,
) -> BTreeMap<TodoId, Priced> {
    plan(entries, records, env, now).map_or_else(BTreeMap::new, |plan| priced(entries, &plan, now))
}

/// The price of each open todo of `entries` that moves a situation, against `plan`.
#[must_use]
pub fn priced(entries: &[Entry], plan: &Plan, now: Instant) -> BTreeMap<TodoId, Priced> {
    entries
        .iter()
        .filter(|entry| entry.is_open())
        .filter_map(|entry| {
            let price = plan.price(&located(entry))?;
            let missed = entry.reading.effects.iter().all(|effects| match effects {
                Effects::Due { deadline, .. } => instant_of(*deadline) <= now,
                Effects::Open { .. } => false,
            });
            let moves: BTreeSet<TodoId> = entry
                .reading
                .effects
                .iter()
                .flat_map(Effects::situations)
                .cloned()
                .collect();
            let price = if missed {
                Price::Missed
            } else {
                Price::Open(price)
            };
            (!moves.is_empty()).then(|| (entry.key.clone(), Priced { price, moves }))
        })
        .collect()
}
