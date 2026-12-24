//! The price of each open todo of a store: the Prodrome's `groups::Plan` read with the moves that
//! the todos state and against the plan as it is. It is not read against a plan where every other
//! todo is done, because two todos that each suffice for one goal would then both read as worth
//! nothing.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::TodoId;
use prodrome_data::instant::instant_of;
use prodrome_fpl::fpl::{Env, Instant, Member, Prodrome, Stores};
use prodrome_reading::groups::{Gap, Groups, Located, Moves, Plan, Shape, Step, located};
use prodrome_todo::event::Effects;
use suzatary_base::zone::Moment;
use suzatary_record::moves::{moves_of, shown};
use suzatary_record::record::Entry;
use suzatary_record::wire::Work;
use suzatary_todo::one_store::{self, Top};

/// An open todo: what it costs, and the goals its effects name, in id order.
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

/// One store as a plan reads it: its rows and the environment that prices them.
#[derive(Clone, Copy)]
pub struct Rows<'a> {
    entries: &'a [Entry],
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
    pub fn new(entries: &'a [Entry], env: &'a Env) -> Self {
        Rows { entries, env }
    }

    #[must_use]
    pub fn entries(&self) -> &'a [Entry] {
        self.entries
    }

    /// The prodrome that holds the rows; none where there are no rows.
    fn home(&self) -> Option<Prodrome> {
        self.entries.first().map(|entry| located(entry).0)
    }

    /// What stands at the top of this store's groups, read at `now`. A store with no rows has no
    /// group.
    #[must_use]
    pub fn top(&self, now: Instant) -> Top {
        self.alone(now).map_or(Top::NoGoals, |(.., top)| top)
    }

    /// The store alone, its prodrome, and what stands at the top of its groups. A store with no
    /// rows has none.
    fn alone(&self, now: Instant) -> Option<(Stores, Prodrome, Top)> {
        let home = self.home()?;
        let stores = Stores::new().with(home.clone(), member(self.env));
        let top = one_store::top(&Groups::read(self.entries, now, &stores), &home);
        Some((stores, home, top))
    }

    /// The plan of this store alone: the levels of its goals, and the prices of its todos under its
    /// own root. A store with no one root has the levels and no price, and one with no rows has no
    /// plan.
    #[must_use]
    pub fn own(&self, now: Instant) -> Option<Plan> {
        let (stores, home, top) = self.alone(now)?;
        match top {
            Top::One(root) => plan(&[*self], &stores, &(home, root), now),
            Top::NoGoals | Top::Unranked(_) => {
                Plan::read_unpriced(self.entries, now, &Moves::of(self.entries), &stores).ok()
            }
        }
    }

    /// What each open todo does for its goals, read as [`Rows::own`] reads the store. A todo with no
    /// goal and no deadline has no entry.
    #[must_use]
    pub fn works(&self, now: Moment) -> BTreeMap<TodoId, Vec<Work>> {
        let Some((stores, ..)) = self.alone(instant_of(now.at)) else {
            return BTreeMap::new();
        };
        let open = self.entries.iter().filter(|entry| entry.is_open());
        let mut works = shown(self.entries, open, now, &stores).unwrap_or_default();
        works.retain(|_, works| !works.is_empty());
        works
    }

    /// The pull and the cover, under this store's own root, of each of `situations` and of each todo
    /// that an open todo moves. A store with no one root has none.
    ///
    /// An open todo outside the moved set raises itself to 1, which covers it whole. A situation
    /// that nothing moves is what a gap shows, so this reading names the situations as moved.
    #[must_use]
    pub fn own_gaps(
        &self,
        situations: impl IntoIterator<Item = Located>,
        now: Instant,
        step: Step,
    ) -> Option<BTreeMap<Located, Gap>> {
        let (stores, home, top) = self.alone(now)?;
        let root = match top {
            Top::One(root) => (home, root),
            Top::NoGoals | Top::Unranked(_) => return None,
        };
        let goals: BTreeSet<Located> = self
            .entries
            .iter()
            .filter(|entry| entry.is_open())
            .flat_map(|entry| {
                let (store, _) = located(entry);
                moves_of(entry)
                    .into_iter()
                    .map(move |goal| (store.clone(), goal))
            })
            .chain(situations)
            .collect();
        let moves = goals.iter().cloned().collect();
        let mut gaps = Plan::gaps_with(self.entries, &root, now, &moves, &stores, step).ok()?;
        gaps.retain(|at, _| goals.contains(at));
        Some(gaps)
    }
}

fn member(env: &Env) -> Member {
    Member {
        env: env.clone(),
        ..Member::default()
    }
}

/// The rows of `stores` as one set.
fn set_of<'a>(stores: &'a [Rows<'_>]) -> Cow<'a, [Entry]> {
    match stores {
        [one] => Cow::Borrowed(one.entries),
        many => Cow::Owned(many.iter().flat_map(|rows| rows.entries).cloned().collect()),
    }
}

/// The plan of `stores`, read at `now` against `against` under `objective`. The library refuses a
/// plan only for a term that `Group::new` did not check, which no store gives.
#[must_use]
pub fn plan(
    stores: &[Rows<'_>],
    against: &Stores,
    objective: &Located,
    now: Instant,
) -> Option<Plan> {
    let set = set_of(stores);
    Plan::read_with(&set, objective, now, &Moves::of(&set), against).ok()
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

/// The price of each open todo of `rows` that moves something, under its store's own root, read at
/// `now`. A store without a root has none.
#[must_use]
pub fn prices(rows: &Rows<'_>, now: Instant) -> BTreeMap<TodoId, Priced> {
    rows.own(now)
        .map_or_else(BTreeMap::new, |plan| priced(rows.entries, &plan, now))
}

/// The price of each open todo of `entries` that moves something, against `plan`. A todo that names
/// no goal and gains nothing has no entry; a member of a group gains without naming one.
#[must_use]
pub fn priced(entries: &[Entry], plan: &Plan, now: Instant) -> BTreeMap<TodoId, Priced> {
    entries
        .iter()
        .filter(|entry| entry.is_open())
        .filter_map(|entry| {
            let price = plan.price(&located(entry))?;
            let moves = moves_of(entry);
            if moves.is_empty() && price >= 1.0 {
                return None;
            }
            let missed = !entry.reading.effects.is_empty()
                && entry.reading.effects.iter().all(|effects| match effects {
                    Effects::Due { deadline, .. } => instant_of(*deadline) <= now,
                    Effects::Open { .. } => false,
                });
            let price = if missed {
                Price::Missed
            } else {
                Price::Open(price)
            };
            Some((entry.key.clone(), Priced { price, moves }))
        })
        .collect()
}
