//! The laws of an edit of what a todo does for its goals. It changes no goal's level now, and each
//! goal that it does not name keeps what it would be with the todo done. A goal that it sets reads
//! as it was set, and one that it drops is held down no longer.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use prodrome_data::event::TodoId;
use prodrome_data::instant::instant_of;
use prodrome_data::level::Level;
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::{self, Stores};
use prodrome_reading::groups::{Moved, Plan, located};
use prodrome_reading::view;
use prodrome_reading::work::Link;
use prodrome_todo::event::mk_spec_revised;
use proptest::prelude::*;
use suzatary_base::refusal::Refusal;
use suzatary_base::zone::{Moment, Zone};
use suzatary_record::moves::{Due, MoveEdit, Moving, ends};
use suzatary_record::record::{EventKind, MarkupSource, TodoEvent, mk_authored};
use suzatary_record::todo::Patch;
use suzatary_signatures::believed::Preview;
use suzatary_todo::authoring::defer;
use suzatary_todo::undo::{STORE_MOVED, undo};
use suzatary_todo::work::{bookkeeping, revise_moves, stated};

const TODO: &str = "t";

fn at(month: u32, day: u32) -> Datetime {
    Datetime::new(2026, month, day, 9, 0, 0, 0).expect("an instant")
}

fn authored(id: &str, kind: &str, level: f64) -> TodoEvent {
    mk_authored(
        id,
        at(9, 1),
        "ada",
        kind,
        at(9, 1),
        MarkupSource::escaped("A title"),
        fpl::mk_flat(level).expect("a term"),
        vec!["a reason".to_owned()],
        "",
        MarkupSource::empty(),
        None,
        Vec::new(),
        Vec::new(),
        "",
    )
    .expect("a record")
}

fn id(goal: usize) -> TodoId {
    TodoId::new(format!("g{goal}")).expect("an id")
}

/// What the store holds of one goal, and what the edit asks of it. A part is of the way from the
/// goal's level now to 1.
#[derive(Debug, Clone)]
struct Goal {
    level: f64,
    held: Option<f64>,
    asked: Asked,
}

#[derive(Debug, Clone)]
enum Asked {
    Nothing,
    Set(f64),
    Drop,
}

fn goal() -> impl Strategy<Value = Goal> {
    let part = || 0.01..0.99_f64;
    let held = prop::option::of(part()).prop_flat_map(move |held| {
        let set = part().prop_map(Asked::Set);
        let asked = match held {
            None => prop_oneof![Just(Asked::Nothing), set].boxed(),
            Some(_) => prop_oneof![Just(Asked::Nothing), set, Just(Asked::Drop)].boxed(),
        };
        (Just(held), asked)
    });
    (0.01..0.95_f64, held).prop_map(|(level, (held, asked))| Goal { level, held, asked })
}

fn due() -> impl Strategy<Value = Patch<Due>> {
    prop_oneof![
        Just(Patch::Keep),
        Just(Patch::Set(Due::Never)),
        (1..28_u32).prop_map(|day| {
            Patch::Set(Due::Day(
                NaiveDate::from_ymd_opt(2026, 11, day).expect("a day"),
            ))
        }),
    ]
}

fn done(goal: &Goal, part: f64) -> Level {
    Level::new(goal.level + part * (1.0 - goal.level)).expect("a level")
}

fn set(goal: usize, done: Level) -> MoveEdit {
    MoveEdit::Set(Link {
        goal: id(goal),
        now: None,
        done: Some(done),
        missed: None,
    })
}

fn edited(
    chain: &Preview,
    edits: Vec<MoveEdit>,
    due: Patch<Due>,
    day: u32,
) -> Result<Preview, Refusal> {
    let moving = Moving {
        todo: TODO.to_owned(),
        edits,
        due,
        why: String::new(),
    };
    let now = Moment {
        at: at(9, day),
        zone: Zone::UTC,
    };
    let events = revise_moves(chain.sides(), &moving, now, "ada", &Untrusted::none())?;
    let mut chain = chain.clone();
    for event in events {
        chain.ahead(event).expect("a write");
    }
    Ok(chain)
}

/// What a page says at one instant.
struct Said {
    /// The level of each goal.
    now: Vec<f64>,
    /// What the todo does for each goal that it holds down.
    moved: BTreeMap<TodoId, Moved>,
    dated: bool,
}

fn said(chain: &Preview, goals: usize) -> Said {
    let (nodes, bodies) = chain.sides();
    let when = at(9, 9);
    let read =
        view::read_with(nodes, bodies, when, &Untrusted::none(), &Stores::new()).expect("reads");
    let plan = Plan::read_unpriced(&read.entries, instant_of(when), &read.set).expect("a plan");
    let row = |todo: &str| {
        read.entries
            .iter()
            .find(|row| row.key.as_str() == todo)
            .expect("a row")
    };
    let todo = row(TODO);
    Said {
        now: (0..goals)
            .map(|n| plan.level(&located(row(id(n).as_str()))).expect("a level"))
            .collect(),
        moved: Plan::moved_with(&read.entries, [todo], instant_of(when), &read.set)
            .expect("levels")
            .remove(&located(todo))
            .unwrap_or_default(),
        dated: !ends(todo, &read.set).is_empty(),
    }
}

fn near(one: f64, other: f64) -> bool {
    (one - other).abs() < 1e-9
}

proptest! {
    #[test]
    fn an_edit_changes_what_it_names(
        goals in prop::collection::vec(goal(), 1..5),
        was_dated in any::<bool>(),
        due in due(),
    ) {
        let mut history = vec![authored(TODO, "todo", 0.75)];
        history.extend(goals.iter().enumerate().map(|(n, goal)| {
            authored(id(n).as_str(), "situation", goal.level)
        }));
        let held: Vec<MoveEdit> = goals.iter().enumerate()
            .filter_map(|(n, goal)| Some(set(n, done(goal, goal.held?))))
            .collect();
        let day = NaiveDate::from_ymd_opt(2026, 10, 20).expect("a day");
        let first = if was_dated { Patch::Set(Due::Day(day)) } else { Patch::Keep };
        let chain = Preview::chain(&history);
        let chain = if held.is_empty() && !was_dated {
            chain
        } else {
            edited(&chain, held, first, 2).expect("the first links")
        };
        let before = said(&chain, goals.len());
        for (goal, now) in goals.iter().zip(&before.now) {
            prop_assert!(near(goal.level, *now), "a link moved {goal:?} to {now}");
        }

        let edits: Vec<MoveEdit> = goals.iter().enumerate()
            .filter_map(|(n, goal)| match goal.asked {
                Asked::Nothing => None,
                Asked::Drop => Some(MoveEdit::Drop(id(n))),
                Asked::Set(part) => Some(set(n, done(goal, part))),
            })
            .collect();
        let will_be_dated = match due {
            Patch::Keep => was_dated,
            Patch::Set(Due::Day(_)) => true,
            Patch::Set(Due::Never) => false,
        };
        let nothing = edits.is_empty() && was_dated == will_be_dated
            && !matches!(due, Patch::Set(Due::Day(_)));
        let after = match edited(&chain, edits, due, 3) {
            Err(refusal) => {
                prop_assert!(nothing, "{}", refusal.message());
                return Ok(());
            }
            Ok(chain) => said(&chain, goals.len()),
        };
        prop_assert_eq!(after.dated, will_be_dated);
        for (n, goal) in goals.iter().enumerate() {
            prop_assert!(near(goal.level, after.now[n]), "{goal:?} reads {}", after.now[n]);
            let told = after.moved.get(&id(n)).and_then(|moved| moved.done);
            let asked = match goal.asked {
                Asked::Nothing => goal.held,
                Asked::Set(part) => Some(part),
                Asked::Drop => None,
            };
            match (asked, told) {
                (None, None) => {}
                (Some(part), Some(told)) => prop_assert!(near(done(goal, part).get(), told)),
                (asked, told) => prop_assert!(false, "{goal:?}: {asked:?} but {told:?}"),
            }
        }
    }
}

/// One deadline serves every goal of a todo, so the level of one goal once it has passed gives the
/// level of each other. Where they disagree, the words name the level that holds.
#[test]
fn levels_of_one_deadline_that_cannot_all_be_are_refused() {
    let level = |percent: u32| Level::new(f64::from(percent) / 100.0).expect("a level");
    let chain = Preview::chain(&[
        authored(TODO, "todo", 0.75),
        authored("g0", "situation", 0.45),
        authored("g1", "situation", 0.6),
    ]);
    let day = NaiveDate::from_ymd_opt(2026, 10, 20).expect("a day");
    let both = |first: u32| {
        let edits = [(0, 90, first), (1, 80, 48)].map(|(goal, done, missed)| {
            MoveEdit::Set(Link {
                goal: id(goal),
                now: None,
                done: Some(level(done)),
                missed: Some(level(missed)),
            })
        });
        edited(&chain, edits.to_vec(), Patch::Set(Due::Day(day)), 2)
    };
    let Err(refused) = both(30) else {
        panic!("levels that cannot all be are taken")
    };
    assert!(
        refused.message().contains("say 18%"),
        "{}",
        refused.message()
    );
    let read = said(&both(18).expect("levels that agree"), 2);
    let missed = |goal: usize| read.moved[&id(goal)].missed.expect("a level");
    assert!(near(missed(0), 0.18) && near(missed(1), 0.48));
}

fn monday() -> Moment {
    Moment {
        at: at(9, 7),
        zone: Zone::UTC,
    }
}

fn on(chain: &Preview, events: Vec<TodoEvent>) -> Preview {
    let mut chain = chain.clone();
    for event in events {
        chain.ahead(event).expect("a write");
    }
    chain
}

/// A goal at 45% that stands at 90% with the todo done.
fn held_down() -> Preview {
    let chain = Preview::chain(&[
        authored(TODO, "todo", 0.75),
        authored("g0", "situation", 0.45),
    ]);
    let done = Level::new(0.9).expect("a level");
    edited(&chain, vec![set(0, done)], Patch::Keep, 2).expect("a link")
}

/// A goal stores what it would be with its open work done, and a deadline falls from what is read.
#[test]
fn a_deadline_on_a_goal_keeps_the_level_that_is_read() {
    let chain = Preview::chain(&[authored("g0", "todo", 0.45), authored(TODO, "todo", 0.75)]);
    let done = Level::new(0.9).expect("a level");
    let chain = edited(&chain, vec![set(0, done)], Patch::Keep, 2).expect("a link");
    let moving = Moving {
        todo: "g0".to_owned(),
        edits: Vec::new(),
        due: Patch::Set(Due::Day(
            NaiveDate::from_ymd_opt(2026, 11, 20).expect("a day"),
        )),
        why: String::new(),
    };
    let events = revise_moves(chain.sides(), &moving, monday(), "ada", &Untrusted::none())
        .expect("a deadline");
    assert!(near(said(&on(&chain, events), 1).now[0], 0.45));
}

/// A deferral is no course, so it would take a deadline away unseen.
#[test]
fn a_todo_with_a_deadline_is_not_put_off() {
    let day = |day| NaiveDate::from_ymd_opt(2026, 10, day).expect("a day");
    let deferred =
        defer(&fpl::mk_flat(0.75).expect("a term"), day(5), monday()).expect("a deferral");
    let put_off = |chain: &Preview| {
        let event =
            mk_spec_revised(TODO, monday().at, "ada", deferred.clone(), "later").expect("an event");
        stated(chain.sides(), event, &Untrusted::none())
    };
    assert!(put_off(&held_down()).is_ok());
    let dated =
        edited(&held_down(), Vec::new(), Patch::Set(Due::Day(day(20))), 3).expect("a deadline");
    let refused = put_off(&dated).expect_err("a deadline stands");
    assert!(
        refused.message().contains("move the deadline instead"),
        "{}",
        refused.message()
    );
}

/// A record with a new spec is one act, also where the spec is written with other numbers than the
/// ones it came with: its undo gives back the words and the spec.
#[test]
fn a_record_with_a_course_is_undone_whole() {
    let chain = held_down();
    let now = monday();
    let end = instant_of(at(10, 20));
    let fall = fpl::mk_decay(0.98, 0.3, end, chrono::Duration::days(5), None).expect("a term");
    let mut record = authored(TODO, "todo", 0.5);
    record.header.at = now.at;
    if let EventKind::Authored(payload) = &mut record.kind {
        payload.spec = fall;
        payload.body = MarkupSource::escaped("Another title");
    }
    let events = stated(chain.sides(), record, &Untrusted::none()).expect("a record");
    let next = on(&chain, events);
    assert!(said(&next, 1).dated);
    let back = undo(next.sides(), TODO, at(9, 8), "ada", &Untrusted::none()).expect("an undo");
    let back = said(&on(&next, back), 1);
    assert!(!back.dated && near(back.now[0], 0.45));
}

/// A link writes what explains its goal, which judges no level unless the link states the level
/// that the goal has now.
#[test]
fn only_a_level_stated_now_judges_a_goal() {
    let chain = Preview::chain(&[
        authored(TODO, "todo", 0.75),
        authored("g0", "situation", 0.45),
    ]);
    let moving = Moving {
        todo: TODO.to_owned(),
        edits: vec![set(0, Level::new(0.9).expect("a level"))],
        due: Patch::Keep,
        why: "the letter says so".to_owned(),
    };
    let events =
        revise_moves(chain.sides(), &moving, monday(), "ada", &Untrusted::none()).expect("a link");
    let read = events
        .iter()
        .find(|event| matches!(event.kind, EventKind::GoalRead(_)))
        .expect("what explains the goal");
    assert!(bookkeeping(read));
    let judged = |note: &str| {
        let mut event = read.clone();
        if let EventKind::GoalRead(read) = &mut event.kind {
            note.clone_into(&mut read.note);
        }
        !bookkeeping(&event)
    };
    for note in [
        "moves +g0=0.9",
        "moves +g0=0.9/0.3 -g1 due 2026-10-20: the letter says so",
        "moves due none",
        "moves +g1=0.4..0.9",
        "moves -overdue -g1",
        STORE_MOVED,
    ] {
        assert!(!judged(note), "{note}");
    }
    for note in [
        "",
        "moves +g0=0.4..0.9",
        "moves house next week",
        "it is worse",
    ] {
        assert!(judged(note), "{note}");
    }
}
