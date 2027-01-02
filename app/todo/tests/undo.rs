//! The laws of undo and redo: an undo gives every register of the last act its value from before,
//! and a redo gives it back. They hold over the acts of one todo, and over the acts that say the
//! level of a goal and of the todos that hold it down.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use prodrome_data::event::{Actor, Hash, TodoId};
use prodrome_data::instant::instant_of;
use prodrome_data::level::Level;
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::{self, Stores};
use prodrome_reading::view;
use prodrome_reading::work::{Cancel, Link};
use prodrome_term::term::Term;
use prodrome_todo::event::{
    mk_cancelled, mk_completed, mk_created, mk_reopened, mk_spec_revised, mk_tended,
};
use proptest::prelude::*;
use suzatary_base::refusal::Refusal;
use suzatary_base::zone::{Moment, Zone};
use suzatary_record::moves::{Due, MoveEdit, Moving};
use suzatary_record::record::{EventKind, MarkupSource, Record, TodoEvent, mk_authored};
use suzatary_record::todo::Patch;
use suzatary_signatures::believed::{Believed, Preview, one_outcome};
use suzatary_signatures::chain_set::Levels;
use suzatary_todo::undo::{Reversal, STORE_MOVED, redo, undo};
use suzatary_todo::work;

const ALPHA: &str = "alpha";

fn untrusted() -> Untrusted {
    Untrusted::of([Actor::new("triage").expect("an actor")])
}

fn at(day: u32) -> Datetime {
    Datetime::new(2026, 9, day, 12, 30, 0, 0).expect("an instant")
}

fn authored(id: &str, kind: &str, day: u32, body: &str, spec: Term) -> TodoEvent {
    mk_authored(
        id,
        at(day),
        "ada",
        kind,
        at(1),
        MarkupSource::escaped(body),
        spec,
        vec!["a reason".to_owned()],
        "",
        MarkupSource::empty(),
        None,
        vec![],
        vec![],
        "",
    )
    .expect("a record")
}

fn level(value: f64) -> Term {
    fpl::mk_flat(value).expect("a level")
}

fn after(chain: &Preview, events: Vec<TodoEvent>) -> Preview {
    let mut chain = chain.clone();
    for event in events {
        chain.ahead(event).expect("a write");
    }
    chain
}

fn undone(chain: &Preview, todo: &str, day: u32) -> Result<Preview, Refusal> {
    undo(chain.sides(), todo, at(day), "ada", &untrusted()).map(|events| after(chain, events))
}

fn redone(chain: &Preview, todo: &str, day: u32) -> Result<Preview, Refusal> {
    redo(chain.sides(), todo, at(day), "ada", &untrusted()).map(|events| after(chain, events))
}

#[test]
fn a_pass_cannot_be_undone_because_the_tendings_only_grow() {
    let chain = Preview::chain(&[
        mk_created(ALPHA, at(1), "ada", "", "").expect("an event"),
        mk_tended(ALPHA, at(2), "ada", "").expect("an event"),
    ]);
    let refusal = undone(&chain, ALPHA, 3).expect_err("a pass stays");
    assert!(
        refusal.message().starts_with("Tended cannot be undone"),
        "{}",
        refusal.message()
    );
}

/// The events that moved a store are no act of a person, and the form before them has no reader.
#[test]
fn the_move_of_a_store_cannot_be_undone() {
    let moved = mk_spec_revised(ALPHA, at(2), "ada", level(0.5), STORE_MOVED).expect("an event");
    let chain = Preview::chain(&[authored(ALPHA, "todo", 1, "body", level(0.4)), moved]);
    let refusal = undone(&chain, ALPHA, 3).expect_err("no act to undo");
    assert!(
        refusal
            .message()
            .contains("moved the store to a new form, which is no act to undo"),
        "{}",
        refusal.message()
    );
}

/// A reversal's note reads back as the same reversal; any other note, an ordinary one or one
/// whose tail is not a hash, reads as none.
#[test]
fn a_reversal_prints_and_reads_one_note() {
    let of = Hash::of_bytes(&[1]);
    for reversal in [Reversal::Undo { of }, Reversal::Redo { of }] {
        assert_eq!(Reversal::of_note(&reversal.note()), Some(reversal));
    }
    for note in [
        "",
        "undo of",
        "undo of not-a-hash",
        "moved to Friday",
        "Undo of x",
    ] {
        assert_eq!(Reversal::of_note(note), None, "{note:?}");
    }
}

#[test]
fn undoing_a_reprice_restores_the_earlier_spec() {
    let chain = Preview::chain(&[
        authored(ALPHA, "todo", 1, "body", level(0.4)),
        mk_spec_revised(ALPHA, at(2), "ada", level(0.2), "").expect("an event"),
    ]);
    let events = undo(chain.sides(), ALPHA, at(3), "ada", &untrusted()).expect("an undo");
    match events.as_slice() {
        [
            TodoEvent {
                kind: EventKind::SpecRevised { spec, .. },
                ..
            },
        ] => assert_eq!(*spec, level(0.4)),
        other => panic!("expected one SpecRevised, got {other:?}"),
    }
}

/// One step of a todo's history. `ResolveThenReopen` is one step, so no generated `Reopened` is
/// groundless.
#[derive(Debug, Clone)]
enum Step {
    Author(Option<f64>),
    Reprice(f64),
    Resolve(Close),
    ResolveThenReopen(Close),
}

#[derive(Debug, Clone, Copy)]
enum Close {
    Completed,
    Cancelled,
}

impl Close {
    fn event(self, id: &str, day: u32) -> TodoEvent {
        match self {
            Self::Completed => mk_completed(id, at(day), "ada", ""),
            Self::Cancelled => mk_cancelled(id, at(day), "ada", ""),
        }
        .expect("an event")
    }
}

fn close() -> impl Strategy<Value = Close> {
    prop_oneof![Just(Close::Completed), Just(Close::Cancelled)]
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        proptest::option::of(0.0f64..1.0).prop_map(Step::Author),
        (0.0f64..1.0).prop_map(Step::Reprice),
        close().prop_map(Step::Resolve),
        close().prop_map(Step::ResolveThenReopen),
    ]
}

/// The chain before the last event of `steps`, and the chain with it.
fn history(steps: &[Step]) -> (Preview, Preview) {
    let mut events = vec![authored(ALPHA, "todo", 1, "seed body", level(0.5))];
    let mut day = 2;
    for step in steps {
        match step {
            Step::Author(spec) => {
                let spec = spec.map_or_else(fpl::mk_absent, level);
                events.push(authored(ALPHA, "todo", day, &format!("body {day}"), spec));
            }
            Step::Reprice(value) => events
                .push(mk_spec_revised(ALPHA, at(day), "ada", level(*value), "").expect("an event")),
            Step::Resolve(close) => events.push(close.event(ALPHA, day)),
            Step::ResolveThenReopen(close) => {
                events.push(close.event(ALPHA, day));
                day += 1;
                events.push(mk_reopened(ALPHA, at(day), "ada", "").expect("an event"));
            }
        }
        day += 1;
    }
    let before = Preview::chain(&events[..events.len() - 1]);
    (before, Preview::chain(&events))
}

/// What the folds say about the one todo: its state, its spec, and its content without the note
/// and the spec that its last record carries.
#[derive(Debug, PartialEq)]
struct Reading {
    state: &'static str,
    specs: Option<Vec<Term>>,
    content: Option<Record>,
}

fn reading(chain: &Preview) -> Reading {
    let todo = TodoId::new(ALPHA).expect("an id");
    let mut believed = Believed::of(chain.sides(), at(30), &untrusted()).expect("folds");
    Reading {
        state: believed
            .env
            .outcomes
            .get(todo.as_str())
            .and_then(one_outcome)
            .map_or("open", |binding| binding.kind()),
        content: believed.record(&todo).map(|record| {
            let mut payload = record.payload.clone();
            payload.note = String::new();
            payload.spec = fpl::mk_absent();
            payload
        }),
        specs: believed.specs.remove(&todo),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// An undo gives the reading before the act, a redo the reading after it, and the undo of an
    /// undo reads as the redo does.
    #[test]
    fn undo_and_redo_restore_what_the_folds_read(
        steps in proptest::collection::vec(step(), 1..6),
    ) {
        let (before, chain) = history(&steps);
        let back = undone(&chain, ALPHA, 20).expect("an undo");
        prop_assert_eq!(reading(&back), reading(&before));
        let again = redone(&back, ALPHA, 21).expect("a redo");
        prop_assert_eq!(reading(&again), reading(&chain));
        let twice = undone(&back, ALPHA, 21).expect("the undo of an undo");
        prop_assert_eq!(reading(&twice), reading(&chain));
    }
}

const GOALS: [&str; 2] = ["garden", "house"];
const TODOS: [&str; 2] = ["seeds", "roof"];

/// An act on a store of two goals and two todos.
#[derive(Debug, Clone)]
enum Act {
    /// The goal with the todo done, as a part of the way from its level to 1.
    Link {
        todo: usize,
        goal: usize,
        part: f64,
    },
    Drop {
        todo: usize,
        goal: usize,
    },
    Due {
        todo: usize,
        due: Due,
    },
    Level {
        goal: usize,
        level: f64,
    },
    Cancel {
        todo: usize,
        how: Cancel,
    },
    Complete {
        todo: usize,
    },
}

impl Act {
    /// The todo that the act is an act on.
    fn on(&self) -> &'static str {
        match self {
            Self::Link { todo, .. }
            | Self::Drop { todo, .. }
            | Self::Due { todo, .. }
            | Self::Cancel { todo, .. }
            | Self::Complete { todo } => TODOS[*todo],
            Self::Level { goal, .. } => GOALS[*goal],
        }
    }

    fn events(&self, chain: &Preview, day: u32) -> Result<Vec<TodoEvent>, Refusal> {
        let (sides, policy) = (chain.sides(), untrusted());
        let now = Moment {
            at: at(day),
            zone: Zone::UTC,
        };
        let moving = |edits, due| {
            let moving = Moving {
                todo: self.on().to_owned(),
                edits,
                due,
                why: String::new(),
            };
            work::revise_moves(sides, &moving, now, "ada", &policy)
        };
        match self {
            Self::Link { goal, part, .. } => {
                let goal = TodoId::new(GOALS[*goal]).expect("an id");
                let now = levels(chain, day)[goal.as_str()].unwrap_or(1.0);
                moving(
                    vec![MoveEdit::Set(Link {
                        goal,
                        now: None,
                        done: Level::new(now + part * (1.0 - now)).ok(),
                        missed: None,
                    })],
                    Patch::Keep,
                )
            }
            Self::Drop { goal, .. } => {
                let goal = TodoId::new(GOALS[*goal]).expect("an id");
                moving(vec![MoveEdit::Drop(goal)], Patch::Keep)
            }
            Self::Due { due, .. } => moving(vec![], Patch::Set(*due)),
            Self::Level { level, .. } => work::revise_percent(
                sides,
                self.on(),
                Level::new(*level).expect("a level"),
                "",
                now,
                "ada",
                &policy,
            ),
            Self::Cancel { how, .. } => {
                work::cancel(sides, self.on(), *how, at(day), "ada", &policy, "")
            }
            Self::Complete { .. } => Ok(vec![Close::Completed.event(self.on(), day)]),
        }
    }
}

fn act() -> impl Strategy<Value = Act> {
    let one = || 0..2_usize;
    let due = prop_oneof![
        Just(Due::Never),
        (20..30_u32)
            .prop_map(|day| Due::Day(NaiveDate::from_ymd_opt(2026, 9, day).expect("a day"))),
    ];
    prop_oneof![
        4 => (one(), one(), 0.05..0.95_f64).prop_map(|(todo, goal, part)| Act::Link { todo, goal, part }),
        1 => (one(), one()).prop_map(|(todo, goal)| Act::Drop { todo, goal }),
        2 => (one(), due).prop_map(|(todo, due)| Act::Due { todo, due }),
        2 => (one(), 0.05..0.95_f64).prop_map(|(goal, level)| Act::Level { goal, level }),
        1 => (one(), prop_oneof![Just(Cancel::NoFault), Just(Cancel::Nobody)])
            .prop_map(|(todo, how)| Act::Cancel { todo, how }),
        1 => one().prop_map(|todo| Act::Complete { todo }),
    ]
}

/// The level of each todo and goal on `day`, to a part in a billion, and none for a closed one.
fn levels(chain: &Preview, day: u32) -> BTreeMap<String, Option<f64>> {
    let (nodes, bodies) = chain.sides();
    let read =
        view::read_with(nodes, bodies, at(day), &untrusted(), &Stores::new()).expect("reads");
    let levels = Levels::of(&read.entries, &read.set, instant_of(at(day))).expect("levels");
    read.entries
        .iter()
        .map(|row| {
            let level = row
                .is_open()
                .then(|| levels.value(row).expect("it links"))
                .flatten()
                .map(|level| (level * 1e9).round() / 1e9);
            (row.key.to_string(), level)
        })
        .collect()
}

/// The levels on each day from `day` on that a deadline of [`act`] can move.
fn ahead(chain: &Preview, day: u32) -> Vec<BTreeMap<String, Option<f64>>> {
    (day..=30).map(|day| levels(chain, day)).collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// The last act on a goal and the todos that hold it down is undone whole: each level reads as
    /// before the act, on that day and after each deadline, and the redo gives the act back.
    #[test]
    fn an_act_that_says_levels_is_undone_whole(acts in proptest::collection::vec(act(), 1..8)) {
        let mut chain = Preview::chain(&[
            authored("garden", "situation", 1, "The garden is planted", level(0.4)),
            authored("house", "situation", 1, "The house is dry", level(0.6)),
            authored("seeds", "todo", 1, "Order the seeds", level(0.7)),
            authored("roof", "todo", 1, "Mend the roof", level(0.8)),
        ]);
        let mut last = None;
        for (day, act) in (2..).zip(&acts) {
            if let Ok(events) = act.events(&chain, day) {
                let next = after(&chain, events);
                last = Some((act.on(), std::mem::replace(&mut chain, next)));
            }
        }
        let Some((todo, before)) = last else { return Ok(()) };
        let back = undone(&chain, todo, 12).expect("an undo");
        prop_assert_eq!(ahead(&back, 12), ahead(&before, 12));
        let again = redone(&back, todo, 13).expect("a redo");
        prop_assert_eq!(ahead(&again, 13), ahead(&chain, 13));
    }
}
