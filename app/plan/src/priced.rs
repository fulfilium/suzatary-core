//! The price of each open todo of a store: the Prodrome's `groups::Plan` read with the moves that
//! the todos state and against the plan as it is (`docs/SITUATIONS-PLAN-2026-12-12.md`, section 4).
//! A store with no effects in force is a tree of links and reads as the library reads it, with no
//! moves. A store that holds effects names its situations by their records' roles.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::{Hash, TodoId};
use prodrome_data::instant::{datetime_of, instant_of};
use prodrome_fpl::fpl::{Env, Instant, Member, Prodrome, Stores};
use prodrome_reading::groups::{Gap, Groups, Located, Moves, Plan, Shape, Step, located};
use prodrome_reading::link;
use prodrome_todo::event::Effects;
use suzatary_record::moves::{deadline_in_force, moves_of};
use suzatary_record::record::{Authored, Entry};
use suzatary_todo::one_store::{self, Top};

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

/// One store as a plan reads it: its rows, their records and the environment that prices them.
#[derive(Clone, Copy)]
pub struct Rows<'a> {
    entries: &'a [Entry],
    records: &'a BTreeMap<Hash, &'a Authored>,
    env: &'a Env,
}

/// What a list prices under.
#[derive(Debug, Clone, PartialEq)]
pub enum Objective {
    /// Each store's rows, under the root of their own store.
    Own,
    /// Every store's rows, under this todo.
    Under(Located),
}

impl<'a> Rows<'a> {
    #[must_use]
    pub fn new(
        entries: &'a [Entry],
        records: &'a BTreeMap<Hash, &'a Authored>,
        env: &'a Env,
    ) -> Self {
        Rows {
            entries,
            records,
            env,
        }
    }

    #[must_use]
    pub fn entries(&self) -> &'a [Entry] {
        self.entries
    }

    /// The prodrome that holds the rows; none where there are no rows.
    fn home(&self) -> Option<Prodrome> {
        self.entries.first().map(|entry| located(entry).0)
    }

    #[must_use]
    pub(crate) fn env(&self) -> &'a Env {
        self.env
    }

    /// The todos of these rows whose record's role says they are situations.
    pub(crate) fn situated(&self) -> impl Iterator<Item = Located> + use<'a> {
        let (entries, records) = (self.entries, self.records);
        entries
            .iter()
            .filter(move |entry| {
                entry
                    .content()
                    .first()
                    .and_then(|name| records.get(name))
                    .is_some_and(|record| record.payload.is_situation())
            })
            .map(located)
    }

    /// What stands at the top of this store's groups, read at `now`. A store with no rows has no
    /// group.
    #[must_use]
    pub fn top(&self, now: Instant) -> Top {
        self.home().map_or(Top::NoGoals, |home| {
            let groups = Groups::read(self.entries, now, &self.stores(&home));
            one_store::top(&groups, &home)
        })
    }

    fn stores(&self, home: &Prodrome) -> Stores {
        Stores::new().with(home.clone(), member(self.env))
    }

    /// The prodrome of the store and its one root, the objective of its own plan. A store with no
    /// one root has none.
    pub(crate) fn own_root(&self, now: Instant) -> Option<(Stores, Located)> {
        let home = self.home()?;
        match self.top(now) {
            Top::One(root) => Some((self.stores(&home), (home, root))),
            Top::NoGoals | Top::Unranked(_) => None,
        }
    }

    /// The plan of this store alone under its own root. A store with no one root has none.
    #[must_use]
    pub fn own(&self, now: Instant) -> Option<Plan> {
        let (stores, root) = self.own_root(now)?;
        plan(&[*self], &stores, &root, now)
    }

    /// The pull and the cover of each situation of this store under its own root, read from the
    /// same rows and moves as [`Rows::own`]. A store with no one root has none.
    #[must_use]
    pub fn own_gaps(&self, now: Instant, step: Step) -> Option<BTreeMap<Located, Gap>> {
        let (stores, root) = self.own_root(now)?;
        gaps(&[*self], &stores, &root, now, step)
    }
}

fn member(env: &Env) -> Member {
    Member {
        env: env.clone(),
        ..Member::default()
    }
}

/// Whether `entries` hold no effects in force: a tree of links, which the library reads with no
/// moves. The plan and the prices both ask this one question.
fn linked(entries: &[Entry]) -> bool {
    Moves::of(entries).is_empty()
}

/// The rows of `stores` as one set, and the situations that their records name.
fn read_of<'a>(stores: &'a [Rows<'_>]) -> (Cow<'a, [Entry]>, Moves) {
    let set: Cow<'_, [Entry]> = match stores {
        [one] => Cow::Borrowed(one.entries),
        many => Cow::Owned(many.iter().flat_map(|rows| rows.entries).cloned().collect()),
    };
    let moves = if linked(&set) {
        std::iter::empty().collect()
    } else {
        stores.iter().flat_map(Rows::situated).collect()
    };
    (set, moves)
}

/// The plan of `stores`, read at `now` against `against` under `objective`. The situations are the
/// todos whose record's role says so. The library refuses a plan only for a term that
/// `Group::new` did not check, which no store gives.
#[must_use]
pub fn plan(
    stores: &[Rows<'_>],
    against: &Stores,
    objective: &Located,
    now: Instant,
) -> Option<Plan> {
    let (set, moves) = read_of(stores);
    Plan::read_with(&set, objective, now, &moves, against).ok()
}

/// The pull and the cover of each situation of `objective`, read as [`plan`] reads: the same rows,
/// moves and stores.
#[must_use]
pub fn gaps(
    stores: &[Rows<'_>],
    against: &Stores,
    objective: &Located,
    now: Instant,
    step: Step,
) -> Option<BTreeMap<Located, Gap>> {
    let (set, moves) = read_of(stores);
    Plan::gaps_with(&set, objective, now, &moves, against, step).ok()
}

/// The stores that the tree below `objective` names, the objective's own among them.
#[must_use]
pub fn reached(plan: &Plan, objective: &Located) -> BTreeSet<Prodrome> {
    let mut stores = BTreeSet::from([objective.0.clone()]);
    if let Some(shape) = plan.shape(objective) {
        named_in(&shape, &mut stores);
    }
    stores
}

fn named_in(shape: &Shape, stores: &mut BTreeSet<Prodrome>) {
    match shape {
        Shape::Leaf(at) | Shape::Loop(at) => {
            stores.insert(at.0.clone());
        }
        Shape::Lacking(_) => {}
        Shape::Group { at, members, .. } => {
            stores.insert(at.0.clone());
            for member in members {
                named_in(member, stores);
            }
        }
    }
}

/// The price of each open todo of `rows` that moves a situation, under its store's own root, read
/// at `now`. In a store with effects, a todo that names no situation has no entry; a store without a
/// root has none.
#[must_use]
pub fn prices(rows: &Rows<'_>, now: Instant) -> BTreeMap<TodoId, Priced> {
    rows.own(now)
        .map_or_else(BTreeMap::new, |plan| priced(rows.entries, &plan, now))
}

/// The price of each open todo of `entries` that moves a situation (every one in a linked store),
/// against `plan`.
#[must_use]
pub fn priced(entries: &[Entry], plan: &Plan, now: Instant) -> BTreeMap<TodoId, Priced> {
    priced_by(entries, now, |at| plan.price(at))
}

/// The price of each open todo of `entries`, as `price` gives it: in a store with effects, those
/// that move a situation; in a linked store, all.
#[must_use]
pub fn priced_by(
    entries: &[Entry],
    now: Instant,
    price: impl Fn(&Located) -> Option<f64>,
) -> BTreeMap<TodoId, Priced> {
    let at = if linked(entries) {
        match datetime_of(now) {
            Ok(at) => Some(at),
            Err(_) => return BTreeMap::new(),
        }
    } else {
        None
    };
    entries
        .iter()
        .filter(|entry| entry.is_open())
        .filter_map(|entry| {
            let price = price(&located(entry))?;
            let (missed, moves) = if let Some(at) = at {
                let goals = link::goals_of(entries, &entry.key, at)
                    .into_iter()
                    .collect();
                let late = deadline_in_force(entries, &entry.key, at)
                    .is_some_and(|deadline| deadline <= now);
                (late, goals)
            } else {
                let missed = entry.reading.effects.iter().all(|effects| match effects {
                    Effects::Due { deadline, .. } => instant_of(*deadline) <= now,
                    Effects::Open { .. } => false,
                });
                (missed, moves_of(entry))
            };
            let price = if missed {
                Price::Missed
            } else {
                Price::Open(price)
            };
            (at.is_some() || !moves.is_empty())
                .then(|| (entry.key.clone(), Priced { price, moves }))
        })
        .collect()
}
