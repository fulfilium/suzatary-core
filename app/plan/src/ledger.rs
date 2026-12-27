//! What the store says about links: each action closed done, with the level of each of its goals
//! just after the close, and the level of each of those goals at each of its later judgments.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_dag::registers::fold;
use prodrome_data::event::TodoId;
use prodrome_data::instant::{Instant, datetime_of, instant_of};
use prodrome_data::literal::ProdromeError;
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::{Prodrome, Stores};
use prodrome_reading::fold::{prodrome_of, readings};
use prodrome_reading::groups::{Moves, Plan};
use prodrome_reading::view;
use prodrome_term::fpl::Outcome;
use prodrome_todo::event::Effects;
use prodrome_todo::todo::Registers;
use suzatary_record::record::{Record, Sides};

/// The closes and the levels of a store read up to one instant.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ledger {
    /// Each action whose last ending is `Completed`, by that instant and its id, with the level
    /// its goals had then. An action with no goal, or whose effects are in conflict, has no entry.
    pub closed: BTreeMap<(Instant, TodoId), BTreeMap<TodoId, f64>>,
    /// For each of those goals, its level at each instant it was judged.
    pub levels: BTreeMap<TodoId, BTreeMap<Instant, f64>>,
}

impl Ledger {
    /// The ledger of the closes of `sides` after `from`, as the store stands at `until`, under the
    /// chain's `untrusted` actors.
    ///
    /// # Errors
    /// The store does not read at an instant of the ledger.
    pub fn of(
        sides: &Sides,
        from: Instant,
        until: Instant,
        untrusted: &Untrusted,
    ) -> Result<Ledger, ProdromeError> {
        let mut ledger = Ledger::default();
        let mut plans = Plans {
            sides,
            untrusted,
            read: BTreeMap::new(),
        };
        for (genesis, todos) in fold(&sides.0).prodromes() {
            let home = prodrome_of(genesis.as_ref());
            let schedules: BTreeMap<_, _> = todos
                .iter()
                .map(|(todo, stream)| (todo, readings(stream, Some(until), untrusted)))
                .collect();
            let mut goals = BTreeSet::new();
            for (todo, schedule) in &schedules {
                let Some((at, moved)) = closed(schedule).filter(|(at, _)| *at > from) else {
                    continue;
                };
                let claims = plans.levels(&home, at, &moved)?;
                if !claims.is_empty() {
                    goals.extend(moved);
                    ledger.closed.insert((at, (*todo).clone()), claims);
                }
            }
            for goal in goals {
                let Some(schedule) = schedules.get(&goal) else {
                    continue;
                };
                for at in judged(schedule).into_iter().filter(|at| *at > from) {
                    let level = plans.levels(&home, at, &BTreeSet::from([goal.clone()]))?;
                    for (goal, level) in level {
                        ledger.levels.entry(goal).or_default().insert(at, level);
                    }
                }
            }
        }
        Ok(ledger)
    }
}

type Schedule<'a> = prodrome_term::schedule::Schedule<Registers<'a, Record>>;

/// The instant the action was completed and its goals then, where both are settled.
fn closed(schedule: &Schedule<'_>) -> Option<(Instant, BTreeSet<TodoId>)> {
    let [Some(Outcome::Completed(at))] =
        <[_; 1]>::try_from(schedule.last().outcomes().into_iter().collect::<Vec<_>>()).ok()?
    else {
        return None;
    };
    let [effects] = <[Effects; 1]>::try_from(schedule.at(at).effects_in_force()).ok()?;
    let goals: BTreeSet<TodoId> = effects.situations().into_iter().cloned().collect();
    (!goals.is_empty()).then_some((at, goals))
}

/// The instants of the goal's judgments: each write of its spec that was in force.
fn judged(schedule: &Schedule<'_>) -> BTreeSet<Instant> {
    schedule
        .knots()
        .iter()
        .flat_map(|(_, registers)| registers.spec_writes())
        .map(|write| instant_of(write.event.header.at))
        .collect()
}

/// The plan of one store at each instant that the ledger reads.
struct Plans<'a> {
    sides: &'a Sides,
    untrusted: &'a Untrusted,
    read: BTreeMap<Instant, Plan>,
}

impl Plans<'_> {
    /// The levels of `goals` at `at`. A goal that has no level then is left out.
    fn levels(
        &mut self,
        home: &Prodrome,
        at: Instant,
        goals: &BTreeSet<TodoId>,
    ) -> Result<BTreeMap<TodoId, f64>, ProdromeError> {
        if !self.read.contains_key(&at) {
            let view::Read { set, entries } = view::read_with(
                &self.sides.0,
                &self.sides.1,
                datetime_of(at)?,
                self.untrusted,
                &Stores::new(),
            )?;
            let plan = Plan::read_unpriced(&entries, at, &Moves::of(&entries), &set)?;
            self.read.insert(at, plan);
        }
        let plan = &self.read[&at];
        Ok(goals
            .iter()
            .filter_map(|goal| Some((goal.clone(), plan.level(&(home.clone(), goal.clone()))?)))
            .collect())
    }
}
