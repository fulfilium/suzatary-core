//! The read-only trial of the link reading (`docs/CHORES-PLAN-2026-12-16.md`, sections 1 to 3 and
//! 6): every open todo of a store priced twice, under today's reading ([`crate::priced`]) and under
//! the links, with counts of how the two lists differ. It holds its own copy of the composition,
//! which stage 4 replaces with the Prodrome's, and it writes nothing. [`Study`] reads a store's
//! inputs once and gives the trial as the store is written, the order under jittered levels, and
//! [`Trial::against`] a reader's order.
//!
//! Where the plan's formula and its law 6 disagree, the law wins. The plan anchors each link at its
//! own judgment, but a link anchored earlier than the goal's latest judgment would then count a
//! change the latest judgment already holds. Here the anchor gives a link its slope, and every link
//! reads its change since the goal's latest judgment.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::num::NonZeroU32;

use chrono::Duration;
use prodrome_dag::registers::fold;
use prodrome_data::event::TodoId;
use prodrome_data::instant::{Instant, instant_of};
use prodrome_data::moves::{Bound, Move};
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::{Delta, Env, Prodrome, Standing, advance, weighted_power_mean};
use prodrome_fpl::plan::{
    Action, Actions, Course, HORIZON, Key, Objective, PLAN_EXPONENT, Plan, Situations, World,
    progress,
};
use prodrome_reading::fold::readings;
use prodrome_reading::groups::{Located, Plan as GroupPlan, located};
use prodrome_term::fpl::Outcome;
use prodrome_term::term::{Closed, Expanded, KernelF, Term, TermF};
use prodrome_todo::event::Effects;
use suzatary_record::record::{Entry, Node};

use crate::ledger::Ledger;
use crate::priced::{Price, Priced, Rows};
use crate::tally::count;

mod against;
mod jitter;
mod study;
mod typed;

pub use against::{Agreement, Reader, Refused};
use jitter::{Draw, Orders};
pub use jitter::{Held, Jitter, Jittered, SpreadRefused};
pub use study::Study;
pub use typed::Typed;

/// A level this far below the believed one reads as below it.
const TOLERANCE: f64 = 1e-9;

/// A chore's cycle in days, which is all its course holds.
type Days = NonZeroU32;

/// How far along a todo is, over time.
#[derive(Debug, Clone)]
enum Fulfillment {
    /// 0 until it is done, 1 from then on.
    OneOff { done: Option<Instant> },
    /// 1 at a pass, 0.5 `days` after it, 0 at twice that and held there. Before the first pass the
    /// course runs from `begun`, the instant the todo became a chore.
    Chore {
        days: Days,
        begun: Instant,
        passes: BTreeSet<Instant>,
    },
}

impl Fulfillment {
    fn at(&self, t: Instant) -> f64 {
        match self {
            Fulfillment::OneOff { done } => f64::from(u8::from(done.is_some_and(|done| done <= t))),
            Fulfillment::Chore {
                days,
                begun,
                passes,
            } => ramp(*days, t - *passes.range(..=t).next_back().unwrap_or(begun)),
        }
    }

    /// The fulfillment at `t`, not before `now`, of the todo done at `now`.
    fn after_done(&self, now: Instant, t: Instant) -> f64 {
        match self {
            Fulfillment::OneOff { .. } => 1.0,
            Fulfillment::Chore { days, .. } => ramp(*days, t - now),
        }
    }
}

/// The course of a chore `age` after its last pass: later than the pass its fulfillment is lower, and
/// before it, 1.
fn ramp(days: Days, age: Duration) -> f64 {
    let minutes = f64::from(i32::try_from(age.num_minutes()).unwrap_or(i32::MAX));
    let cycles = minutes / (1_440.0 * f64::from(days.get()));
    (1.0 - cycles / 2.0).clamp(0.0, 1.0)
}

/// The days of the recurrence that `term` is over `todo`: its body's first point to its last.
fn cycle_of(term: &Term, todo: &TodoId) -> Option<Days> {
    let TermF::Kernel(KernelF::Recur {
        todo: over, term, ..
    }) = term.out()
    else {
        return None;
    };
    let TermF::Kernel(KernelF::Curve { points }) = term.out() else {
        return None;
    };
    let (first, last) = (points.first()?, points.last()?);
    Days::new(u32::try_from((last.at - first.at).num_days()).ok()?)
        .filter(|_| over == todo.as_str())
}

/// The chores among the todos of `nodes`, each with its days and the instant it became one: its
/// current term, the latest that is not absent, is a recurrence over itself.
fn chores(
    nodes: &[Node],
    until: Instant,
    untrusted: &Untrusted,
) -> BTreeMap<TodoId, (Days, Instant)> {
    let mut found = BTreeMap::new();
    for prodrome in fold(nodes).prodromes().values() {
        for (todo, stream) in prodrome {
            let schedule = readings(stream, Some(until), untrusted);
            let terms: Vec<(Instant, &Term)> = schedule
                .knots()
                .iter()
                .filter_map(|(_, registers)| <[_; 1]>::try_from(registers.records()).ok())
                .map(|[record]| (instant_of(record.at), &record.payload.spec))
                .collect();
            let current = terms
                .iter()
                .rev()
                .find(|(_, spec)| !matches!(spec.out(), TermF::Kernel(KernelF::Absent)));
            let begun = terms
                .iter()
                .find_map(|(at, spec)| cycle_of(spec, todo).map(|_| *at));
            if let (Some((_, spec)), Some(begun)) = (current, begun)
                && let Some(days) = cycle_of(spec, todo)
            {
                found.insert(todo.clone(), (days, begun));
            }
        }
    }
    found
}

/// What a goal's level does for one todo's gain: its slope and the todo's fulfillment at the goal's
/// latest judgment.
#[derive(Debug, Clone, Copy)]
struct Link {
    /// The share of the goal's shortfall that the todo done removes: the line through the anchor and
    /// the done level, as an offset on the shortfall (plan, section 1).
    delta: f64,
    latest: f64,
}

impl Link {
    /// The link of a todo to a goal judged at `judged`, with the goal at `done` once the todo is.
    /// The anchor is the latest judgment at which the todo stood below 1. None where there is
    /// none, where the todo does not raise the goal, and where the todo was at its done level at the
    /// latest judgment, which tells nothing about a change since.
    fn of(todo: &Fulfillment, judged: &BTreeMap<Instant, f64>, done: f64) -> Option<Link> {
        let (anchor, believed) = judged
            .iter()
            .rev()
            .map(|(t, level)| (*t, *level))
            .find(|(t, _)| todo.at(*t) < 1.0)?;
        let remaining = (1.0 - done) / (1.0 - believed);
        if remaining >= 1.0 {
            return None;
        }
        let delta = (1.0 - remaining) / (1.0 - todo.at(anchor) * remaining);
        let latest = todo.at(*judged.last_key_value()?.0);
        (delta * latest < 1.0).then_some(Link { delta, latest })
    }

    /// The factor on the goal's shortfall when the todo stands at `now` instead of at the latest
    /// judgment.
    fn factor(self, now: f64) -> f64 {
        (1.0 - self.delta * now) / (1.0 - self.delta * self.latest)
    }
}

/// A situation: how it is believed to be, and the levels it was judged at.
struct Goal {
    id: TodoId,
    believed: Course,
    judged: BTreeMap<Instant, f64>,
}

/// One reading of what a todo does, with the links of its gains.
struct Candidate {
    action: Action,
    links: BTreeMap<Key, Link>,
}

/// Where a todo stands.
enum Life {
    Open,
    Done(Instant),
}

struct Todo {
    key: Key,
    id: TodoId,
    life: Life,
    /// The instant of the todo's first event.
    filed: Instant,
    fulfillment: Fulfillment,
    typed: Typed,
    first: Candidate,
    /// The other candidates of a conflict.
    rivals: Vec<Candidate>,
}

impl Todo {
    fn candidate(&self, rival: Option<usize>) -> &Candidate {
        rival.map_or(&self.first, |rival| &self.rivals[rival])
    }

    fn open(&self) -> bool {
        matches!(self.life, Life::Open)
    }

    fn is_chore(&self) -> bool {
        matches!(self.fulfillment, Fulfillment::Chore { .. })
    }
}

/// A move of an action as the trial reads it.
struct Step<'a> {
    goal: &'a Key,
    done: Move,
    /// The level at or below which the action holds the goal after its deadline, unless done.
    missed: Option<f64>,
}

fn steps(action: &Action) -> Vec<Step<'_>> {
    match action {
        Action::Open(moves) => moves
            .iter()
            .map(|(goal, done)| Step {
                goal,
                done: *done,
                missed: None,
            })
            .collect(),
        Action::Due { moves, .. } => moves
            .iter()
            .map(|(goal, outcome)| Step {
                goal,
                done: outcome.done(),
                missed: Some(outcome.missed().get()),
            })
            .collect(),
    }
}

fn deadline(action: &Action) -> Option<Instant> {
    match action {
        Action::Open(_) => None,
        Action::Due { deadline, .. } => Some(*deadline),
    }
}

/// The action that some effects of a todo of `store` give.
fn action_of(effects: &Effects, store: &Prodrome) -> Action {
    let key = |todo: &TodoId| Key::new(store.clone(), todo.as_str());
    match effects {
        Effects::Open { moves } => Action::Open(
            moves
                .iter()
                .map(|(todo, done)| (key(todo), *done))
                .collect(),
        ),
        Effects::Due { deadline, moves } => Action::Due {
            deadline: instant_of(*deadline),
            moves: moves
                .iter()
                .map(|(todo, outcome)| (key(todo), *outcome))
                .collect(),
        },
    }
}

/// How the trial changes the world to price a todo.
enum Case<'a> {
    /// Every todo as it is.
    AsIs,
    /// This todo done now as one candidate of it reads, in a world where some of its moves hold.
    Done {
        todo: usize,
        rival: Option<usize>,
        world: &'a World,
    },
}

/// How the trial reads the levels of the situations.
enum Levels<'a> {
    /// The courses and judged levels the store holds.
    AsWritten,
    /// Each situation held flat at its level now, moved by the draw, and each judged level moved
    /// the same way, so that a link still passes through its anchor.
    Moved(&'a Draw),
}

/// The situation `id`'s course held flat at its level now as `draw` moves it. A course that reads no
/// level now stays as it is.
fn flat(course: Course, id: &TodoId, draw: &Draw, now: Instant, env: &Env) -> Course {
    course
        .answer(now, env)
        .reading()
        .and_then(|level| progress(draw.level(id, level)).ok())
        .unwrap_or(course)
}

/// What the trial reads of one store at one instant.
struct Reading {
    now: Instant,
    env: Env,
    tree: Expanded,
    goals: BTreeMap<Key, Goal>,
    todos: Vec<Todo>,
    /// For each goal, the todos that move it in some candidate.
    moving: BTreeMap<Key, BTreeSet<usize>>,
}

impl Reading {
    /// The level of `goal` at `at` before the ceilings, and the ceiling: the least level that a
    /// cost, or a deadline missed, holds it to.
    fn level(&self, key: &Key, at: Instant, case: &Case<'_>) -> Option<(f64, f64)> {
        let goal = self.goals.get(key)?;
        let believed = goal.believed.answer(at, &self.env).reading()?;
        let mut shortfall = 1.0 - believed;
        let mut ceiling = 1.0_f64;
        for &i in self.moving.get(key).into_iter().flatten() {
            let todo = &self.todos[i];
            let doing = match case {
                Case::Done { todo, rival, world } if *todo == i => Some((*rival, *world)),
                Case::Done { .. } | Case::AsIs => None,
            };
            let candidate = todo.candidate(doing.and_then(|(rival, _)| rival));
            let due = deadline(&candidate.action);
            for step in steps(&candidate.action)
                .into_iter()
                .filter(|step| step.goal == key)
            {
                let done = doing
                    .is_some_and(|(_, world)| world.holds(&todo.key, step.done.likelihood))
                    && due.is_none_or(|due| self.now <= due);
                match step.done.bound {
                    Bound::AtLeast { .. } => {
                        if let Some(link) = candidate.links.get(key) {
                            let now = if done {
                                todo.fulfillment.after_done(self.now, at)
                            } else {
                                todo.fulfillment.at(at)
                            };
                            shortfall *= link.factor(now);
                        }
                    }
                    Bound::AtMost { level } if done && todo.open() => {
                        ceiling = ceiling.min(level.get());
                    }
                    Bound::AtMost { .. } => {}
                }
                if let (Some(due), Some(missed)) = (due, step.missed)
                    && todo.open()
                    && due < at
                    && !done
                {
                    ceiling = ceiling.min(missed);
                }
            }
        }
        Some(((1.0 - shortfall).clamp(0.0, 1.0), ceiling))
    }

    /// The value of the plan: each goal's level on each day of the horizon as a flat course, the
    /// tree read by the kernel, the days by the weighted power mean.
    fn value(&self, case: &Case<'_>) -> Option<f64> {
        let actions = Actions::default();
        weighted_power_mean(
            HORIZON.iter().filter_map(|&day| {
                let at = advance(self.now, Delta::days(i64::from(day)));
                let situations: Situations = self
                    .goals
                    .keys()
                    .filter_map(|key| {
                        let (composed, ceiling) = self.level(key, at, case)?;
                        // A level in [0, 1], which `progress` takes.
                        Some((key.clone(), progress(composed.min(ceiling)).ok()?))
                    })
                    .collect();
                let objective = Objective {
                    tree: &self.tree,
                    situations: &situations,
                    actions: &actions,
                    env: &self.env,
                    envs: &[],
                    now: self.now,
                    exponent: PLAN_EXPONENT,
                };
                // The weight of the day, as the kernel gives it: 0.1 at day 32.
                let weight = 0.1_f64.powf(f64::from(day) / 32.0);
                Some((weight, objective.reading(&Plan::new(), at)?))
            }),
            PLAN_EXPONENT,
        )
    }

    /// The value of the plan with `todo` done now as `rival` reads, over the worlds of its moves.
    fn expected(&self, i: usize, rival: Option<usize>) -> Option<f64> {
        let todo = &self.todos[i];
        let actions =
            Actions::from_iter([(todo.key.clone(), todo.candidate(rival).action.clone())]);
        World::mix(&actions, std::slice::from_ref(&todo.key))
            .into_iter()
            .try_fold(0.0, |sum, (world, weight)| {
                let case = Case::Done {
                    todo: i,
                    rival,
                    world: &world,
                };
                Some(sum + weight * self.value(&case)?)
            })
    }
}

/// The value of the plan as it is, and with a todo done now, where the todo gives its least price.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Linked {
    pub as_is: f64,
    pub done: f64,
}

impl Linked {
    /// The value as it is over the value with the todo done: low is urgent.
    #[must_use]
    pub fn price(&self) -> f64 {
        if self.done > 0.0 {
            self.as_is / self.done
        } else {
            1.0
        }
    }

    /// What doing it now adds to the value.
    #[must_use]
    pub fn gain(&self) -> f64 {
        self.done - self.as_is
    }
}

/// The two readings of one store's open todos.
#[derive(Debug, Clone, PartialEq)]
pub struct Trial {
    /// Open todos that are neither a goal nor a group, each with the instant of its first event.
    pub filed: BTreeMap<TodoId, Instant>,
    /// The numbers a person types to write the open todos, summed.
    pub typed: Typed,
    /// The open chores among them.
    pub chores: BTreeSet<TodoId>,
    /// The todos that today's reading prices.
    pub today: BTreeMap<TodoId, Priced>,
    /// The todos with a link, a cost or a deadline that moves a goal, which the links price.
    pub by_links: BTreeMap<TodoId, Linked>,
    /// Each goal's level now under the links, with every todo as it is.
    pub levels: BTreeMap<TodoId, f64>,
    /// The goals whose level now is below the believed one.
    pub below: usize,
}

impl Trial {
    /// The todos that both readings price, each with its price today and by links.
    fn both(&self) -> Vec<(&TodoId, f64, f64)> {
        self.by_links
            .iter()
            .filter_map(|(id, linked)| Some((id, self.today_price(id)?, linked.price())))
            .collect()
    }

    fn today_price(&self, id: &TodoId) -> Option<f64> {
        match self.today.get(id)?.price {
            Price::Open(price) => Some(price),
            Price::Missed => None,
        }
    }

    /// Each reading's order of the todos that both price, the most urgent first.
    fn orders(&self) -> Orders {
        let both = self.both();
        Orders {
            today: in_order(&ranks(both.iter().map(|(id, today, _)| (*id, *today)))),
            links: in_order(&ranks(both.iter().map(|(id, _, links)| (*id, *links)))),
        }
    }

    /// The pairs of a reader's order that each reading orders the same way, and the order by date
    /// filed. A reading orders the todos it prices.
    #[must_use]
    pub fn against(&self, reader: &Reader) -> Agreement {
        let today = ranks(
            self.today
                .keys()
                .filter_map(|id| Some((id, self.today_price(id)?))),
        );
        let links = ranks(
            self.by_links
                .iter()
                .map(|(id, linked)| (id, linked.price())),
        );
        let filed = places(self.filed.iter().map(|(id, at)| (id, *at)), Instant::cmp);
        Agreement::of(reader, &today, &links, &filed)
    }

    /// The counts of the trial. The ranks compare the todos that both readings price, each list
    /// ordered by its price, the most urgent first.
    #[must_use]
    pub fn counts(&self) -> Counts {
        let today_price = |id: &TodoId| self.today_price(id);
        let both = self.both();
        let today = ranks(both.iter().map(|(id, today, _)| (*id, *today)));
        let links = ranks(both.iter().map(|(id, _, links)| (*id, *links)));
        let mut counts = Counts {
            open: self.filed.len(),
            typed_today: self.typed.today,
            typed_links: self.typed.links,
            priced_today: self.today.keys().filter_map(today_price).count(),
            priced_links: both.len(),
            chores: self.chores.len(),
            chores_today: self.chores.iter().filter_map(today_price).count(),
            chores_links: self
                .chores
                .iter()
                .filter(|id| today.contains_key(id))
                .count(),
            below: self.below,
            ..Counts::default()
        };
        for (id, was) in &today {
            let now = links[id];
            let chore = usize::from(self.chores.contains(*id));
            let by = was.abs_diff(now);
            match was.cmp(&now) {
                Ordering::Greater => {
                    counts.up += 1;
                    counts.up_most = counts.up_most.max(by);
                    counts.chores_up += chore;
                }
                Ordering::Less => {
                    counts.down += 1;
                    counts.down_most = counts.down_most.max(by);
                    counts.chores_down += chore;
                }
                Ordering::Equal => {
                    counts.same += 1;
                    counts.chores_same += chore;
                }
            }
        }
        counts
    }
}

/// The todos of `ranks` by place.
fn in_order(ranks: &BTreeMap<&TodoId, usize>) -> Vec<TodoId> {
    let mut list: Vec<(&&TodoId, &usize)> = ranks.iter().collect();
    list.sort_by_key(|(_, place)| **place);
    list.into_iter().map(|(id, _)| (*id).clone()).collect()
}

/// The place of each todo in the list by price, the most urgent first, ties by name.
fn ranks<'a>(prices: impl Iterator<Item = (&'a TodoId, f64)>) -> BTreeMap<&'a TodoId, usize> {
    places(prices, f64::total_cmp)
}

/// The place of each todo in the list by `by`, the first first, ties by name.
fn places<'a, K>(
    keys: impl Iterator<Item = (&'a TodoId, K)>,
    by: impl Fn(&K, &K) -> Ordering,
) -> BTreeMap<&'a TodoId, usize> {
    let mut list: Vec<(&TodoId, K)> = keys.collect();
    list.sort_by(|(a, x), (b, y)| by(x, y).then_with(|| a.cmp(b)));
    list.into_iter()
        .enumerate()
        .map(|(place, (id, _))| (id, place))
        .collect()
}

/// What the trial prints: counts only.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub open: usize,
    pub priced_today: usize,
    pub priced_links: usize,
    pub chores: usize,
    pub chores_today: usize,
    pub chores_links: usize,
    pub same: usize,
    pub up: usize,
    pub down: usize,
    pub up_most: usize,
    pub down_most: usize,
    pub chores_up: usize,
    pub chores_down: usize,
    pub chores_same: usize,
    pub below: usize,
    pub typed_today: usize,
    pub typed_links: usize,
}

impl fmt::Display for Counts {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            out,
            "open {}; priced today {}, by links {}; chores {} (priced today {}, by links {})",
            self.open,
            self.priced_today,
            self.priced_links,
            self.chores,
            self.chores_today,
            self.chores_links
        )?;
        writeln!(
            out,
            "rank: same {}, up {}, down {}; largest move up {}, down {}",
            self.same, self.up, self.down, self.up_most, self.down_most
        )?;
        writeln!(
            out,
            "chores: up {}, down {}, same {}",
            self.chores_up, self.chores_down, self.chores_same
        )?;
        writeln!(
            out,
            "goals read below their judged level now {}",
            self.below
        )?;
        write!(
            out,
            "numbers typed over {} open todos: today {} (mean {:.2}), links {} (mean {:.2})",
            self.open,
            self.typed_today,
            mean(self.typed_today, self.open),
            self.typed_links,
            mean(self.typed_links, self.open)
        )
    }
}

/// `total` over `of`, 0 where there is nothing to divide by.
fn mean(total: usize, of: usize) -> f64 {
    if of == 0 {
        0.0
    } else {
        count(total) / count(of)
    }
}

impl Reading {
    fn of(
        rows: &Rows<'_>,
        plan: &GroupPlan,
        ledger: &Ledger,
        chores: &BTreeMap<TodoId, (Days, Instant)>,
        tree: Expanded,
        now: Instant,
        levels: &Levels<'_>,
    ) -> Reading {
        let env = rows.env().clone();
        let situations: BTreeSet<Located> = rows.situated().collect();
        let entries: Vec<(&Entry, Located)> = rows
            .entries()
            .iter()
            .map(|entry| (entry, located(entry)))
            .filter(|(_, at)| plan.group(at).is_none())
            .collect();
        let goals: BTreeMap<Key, Goal> = entries
            .iter()
            .filter(|(_, at)| situations.contains(at))
            .filter_map(|(entry, at)| {
                let believed = if entry.is_open() {
                    match entry.linked().at(now) {
                        Standing::Term(closed) => course(closed),
                        Standing::OnLoop | Standing::Unknown(_) => {
                            return None;
                        }
                    }
                } else {
                    // A situation that is no longer open reads 1, which `progress` takes.
                    progress(1.0).ok()?
                };
                let judged = ledger.levels.get(&entry.key).cloned().unwrap_or_default();
                let (believed, judged) = match levels {
                    Levels::AsWritten => (believed, judged),
                    Levels::Moved(draw) => (
                        flat(believed, &entry.key, draw, now, rows.env()),
                        judged
                            .into_iter()
                            .map(|(at, level)| (at, draw.level(&entry.key, level)))
                            .collect(),
                    ),
                };
                let goal = Goal {
                    id: entry.key.clone(),
                    believed,
                    judged,
                };
                Some((Key::new(at.0.clone(), at.1.as_str()), goal))
            })
            .collect();
        let todos: Vec<Todo> = entries
            .iter()
            .filter(|(_, at)| !situations.contains(at))
            .filter_map(|(entry, at)| todo_of(entry, at, chores, &env, &goals, now))
            .collect();
        let mut moving: BTreeMap<Key, BTreeSet<usize>> = BTreeMap::new();
        for (i, todo) in todos.iter().enumerate() {
            for candidate in std::iter::once(&todo.first).chain(&todo.rivals) {
                for step in steps(&candidate.action) {
                    moving.entry(step.goal.clone()).or_default().insert(i);
                }
            }
        }
        Reading {
            now,
            env,
            tree,
            goals,
            todos,
            moving,
        }
    }

    /// The courses of the situations.
    fn situations(&self) -> Situations {
        self.goals
            .iter()
            .map(|(key, goal)| (key.clone(), goal.believed.clone()))
            .collect()
    }

    /// The price of each open todo today's reading gives it under the situations of this reading:
    /// the kernel's price of its first candidate, and the least over its other candidates.
    fn today_prices(&self, home: &Prodrome) -> BTreeMap<Key, f64> {
        let open: Vec<&Todo> = self.todos.iter().filter(|todo| todo.open()).collect();
        let actions: Actions = open
            .iter()
            .map(|todo| (todo.key.clone(), todo.first.action.clone()))
            .collect();
        let (situations, blank, envs) = (
            self.situations(),
            Env::default(),
            [(home.clone(), &self.env)],
        );
        let objective = Objective {
            tree: &self.tree,
            situations: &situations,
            actions: &actions,
            env: &blank,
            envs: &envs,
            now: self.now,
            exponent: PLAN_EXPONENT,
        };
        let none = Plan::new();
        let keys: Vec<Key> = open.iter().map(|todo| todo.key.clone()).collect();
        let lefts: Vec<&[Key]> = keys.iter().map(std::slice::from_ref).collect();
        let prices = objective.prices_of(&none, &lefts);
        keys.into_iter()
            .zip(prices)
            .zip(open)
            .map(|((key, price), todo)| {
                let least = todo.rivals.iter().fold(price, |least, rival| {
                    let actions = actions.replacing(&key, rival.action.clone());
                    let rival = Objective {
                        actions: &actions,
                        ..objective
                    };
                    least.min(rival.price(&none, &key))
                });
                (key, least)
            })
            .collect()
    }

    fn trial(&self, today: BTreeMap<TodoId, Priced>) -> Trial {
        let as_is = self.value(&Case::AsIs);
        let mut by_links = BTreeMap::new();
        for (i, todo) in self
            .todos
            .iter()
            .enumerate()
            .filter(|(_, todo)| todo.open())
        {
            let Some(as_is) = as_is.filter(|_| moves_something(todo)) else {
                continue;
            };
            let rivals = std::iter::once(None).chain((0..todo.rivals.len()).map(Some));
            let least = rivals
                .filter_map(|rival| self.expected(i, rival))
                .map(|done| Linked { as_is, done })
                .min_by(|a, b| a.price().total_cmp(&b.price()));
            if let Some(linked) = least {
                by_links.insert(todo.id.clone(), linked);
            }
        }
        let levels: BTreeMap<TodoId, (f64, f64, f64)> = self
            .goals
            .iter()
            .filter_map(|(key, goal)| {
                let at = self.now;
                let (composed, ceiling) = self.level(key, at, &Case::AsIs)?;
                let believed = goal.believed.answer(at, &self.env).reading()?;
                Some((goal.id.clone(), (composed, ceiling, believed)))
            })
            .collect();
        let open = || self.todos.iter().filter(|todo| todo.open());
        Trial {
            filed: open().map(|todo| (todo.id.clone(), todo.filed)).collect(),
            typed: open().fold(Typed::default(), |sum, todo| sum.add(todo.typed)),
            chores: self
                .todos
                .iter()
                .filter(|todo| todo.open() && todo.is_chore())
                .map(|todo| todo.id.clone())
                .collect(),
            today,
            by_links,
            below: levels
                .values()
                .filter(|(composed, _, believed)| *composed < believed - TOLERANCE)
                .count(),
            levels: levels
                .into_iter()
                .map(|(id, (composed, ceiling, _))| (id, composed.min(ceiling)))
                .collect(),
        }
    }
}

/// A situation's believed course: a decay is missed after its end date and every other function is
/// ongoing, as the Prodrome's reading of groups takes it.
fn course(closed: &Closed) -> Course {
    if let KernelF::Decay { end_date, .. } = closed.out() {
        Course::Missable {
            term: closed.clone(),
            deadline: *end_date,
        }
    } else {
        Course::Open(closed.clone())
    }
}

/// The todo an entry is: none where it was cancelled or its outcome is in conflict.
fn todo_of(
    entry: &Entry,
    at: &Located,
    chores: &BTreeMap<TodoId, (Days, Instant)>,
    env: &Env,
    goals: &BTreeMap<Key, Goal>,
    now: Instant,
) -> Option<Todo> {
    let life = match entry.reading.outcome.iter().collect::<Vec<_>>().as_slice() {
        [None] => Life::Open,
        [Some(Outcome::Completed(done))] => Life::Done(*done),
        [Some(Outcome::Cancelled(_))] | [] | [_, _, ..] => return None,
    };
    let fulfillment = match (&life, chores.get(&entry.key)) {
        (Life::Open, Some((days, begun))) => Fulfillment::Chore {
            days: *days,
            begun: *begun,
            passes: env
                .tended
                .get(entry.key.as_str())
                .cloned()
                .unwrap_or_default(),
        },
        (Life::Open, None) => Fulfillment::OneOff { done: None },
        (Life::Done(done), _) => Fulfillment::OneOff { done: Some(*done) },
    };
    let (first, rivals) = entry.reading.effects.split_first()?;
    let candidate =
        |effects: &Effects| Candidate::of(action_of(effects, &at.0), &life, &fulfillment, goals);
    let first = candidate(first);
    let own = typed::own(entry.spec(), now);
    Some(Todo {
        key: Key::new(at.0.clone(), at.1.as_str()),
        id: entry.key.clone(),
        filed: instant_of(entry.begun),
        typed: Typed::of(
            own,
            matches!(fulfillment, Fulfillment::Chore { .. }),
            &first.action,
        ),
        first,
        rivals: rivals.iter().map(candidate).collect(),
        life,
        fulfillment,
    })
}

impl Candidate {
    /// The links of the gains of `action`. A todo done after its deadline raised nothing.
    fn of(
        action: Action,
        life: &Life,
        todo: &Fulfillment,
        goals: &BTreeMap<Key, Goal>,
    ) -> Candidate {
        let late =
            matches!((life, deadline(&action)), (Life::Done(done), Some(due)) if *done > due);
        let links = steps(&action)
            .into_iter()
            .filter(|_| !late)
            .filter_map(|step| match step.done.bound {
                Bound::AtLeast { level } => {
                    let link = Link::of(todo, &goals.get(step.goal)?.judged, level.get())?;
                    Some((step.goal.clone(), link))
                }
                Bound::AtMost { .. } => None,
            })
            .collect();
        Candidate { action, links }
    }

    /// Whether the todo done changes any goal's level in this reading of it.
    fn moves(&self) -> bool {
        !self.links.is_empty()
            || steps(&self.action)
                .iter()
                .any(|step| matches!(step.done.bound, Bound::AtMost { .. }))
    }
}

fn moves_something(todo: &Todo) -> bool {
    std::iter::once(&todo.first)
        .chain(&todo.rivals)
        .any(Candidate::moves)
}
