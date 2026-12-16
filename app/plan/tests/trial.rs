//! The trial of the link reading on fixture stores: the two tables of
//! `docs/CHORES-PLAN-2026-12-16.md` (section 2, two one-offs on one goal, and section 3, a 7-day
//! chore), and the two rankings of a store that holds all three todos.

use prodrome_data::event::{Hash, seal_hash};
use prodrome_data::genesis::mk_genesis;
use prodrome_data::policy::Untrusted;
use prodrome_term::fpl;
use prodrome_term::term::CurvePoint;
use prodrome_todo::event::{mk_completed, mk_tended};
use prodrome_todo::group::Edge;
use std::num::NonZeroU32;
use suzatary_plan::priced::{Price, Rows};

use suzatary_plan::trial::{Jitter, Study, Trial};
use suzatary_record::decoration::records_of;
use suzatary_record::record::{Envelope, Record, TodoEvent};
use suzatary_signatures::believed::Preview;
use suzatary_signatures::chain_set::Read;

use crate::situations::{at, chain, component, effects, gain, id, open_moves, record, record_at};

/// A store begun by a genesis, then each event in order.
fn store(seed: u128, events: Vec<TodoEvent>) -> Vec<(Hash, Envelope)> {
    let begun = Envelope::Genesis(mk_genesis("todos", &format!("{seed:032x}")).expect("a genesis"));
    let home = seal_hash(&begun);
    let mut preview = Preview::of(vec![(home, begun)]).expect("a history");
    for event in events {
        preview.ahead(event).expect("written ahead");
    }
    preview.objects().to_vec()
}

/// What `read` makes of the study of `objects` at noon on `day`.
fn studied<T>(objects: Vec<(Hash, Envelope)>, day: u32, study: impl FnOnce(&Study<'_>) -> T) -> T {
    let chain = chain();
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), objects)]);
    let set = read.set(at(day));
    let entries = set.entries(&chain).expect("it reads");
    let held = set.held(&chain).expect("it is held");
    let env = set.env(&chain).expect("it reads").expect("an env");
    let records = records_of(&held.sides.0);
    let rows = Rows::new(&entries, &records, &env);
    study(&Study::of(&rows, &held.sides.0, held.untrusted, set.instant()).expect("one root"))
}

/// The trial of `objects` read at noon on `day`.
#[expect(
    clippy::redundant_closure_for_method_calls,
    reason = "`Study::trial` names one lifetime where the closure takes any"
)]
fn trial(objects: Vec<(Hash, Envelope)>, day: u32) -> Trial {
    studied(objects, day, |study| study.trial())
}

fn flat(value: f64) -> prodrome_term::term::Term {
    fpl::mk_flat(value).expect("a flat")
}

fn judged(goal: &str, value: f64, day: u32) -> TodoEvent {
    record_at("situation", goal, flat(value), day)
}

fn root(goals: &[&str]) -> TodoEvent {
    component(
        "root",
        -4.0,
        goals.iter().map(|goal| Edge::to(id(goal))).collect(),
    )
}

/// The todos `a` and `b` of section 2 on one goal judged 0.5, each read with the others as they
/// stood: `done` of them completed on day 2, the root the goal alone, read on day 3.
fn two_one_offs(to: (f64, f64), done: &[&str]) -> Trial {
    let mut events = vec![
        judged("goal", 0.5, 1),
        record("todo", "a", fpl::mk_absent()),
        record("todo", "b", fpl::mk_absent()),
        root(&["goal"]),
        effects("a", open_moves(vec![("goal", gain(to.0))])),
        effects("b", open_moves(vec![("goal", gain(to.1))])),
    ];
    for todo in done {
        events.push(mk_completed::<Record>(todo, at(2), "ada", "").expect("completed"));
    }
    trial(store(1, events), 3)
}

fn level_of(trial: &Trial, goal: &str) -> f64 {
    trial.levels[&id(goal)]
}

fn gain_of(trial: &Trial, todo: &str) -> f64 {
    trial.by_links[&id(todo)].gain()
}

fn near(left: f64, right: f64) {
    assert!((left - right).abs() < 0.001, "{left} is not {right}");
}

/// Section 2's table, the shortfall columns: each todo removes its share of what is missing.
#[test]
fn the_shortfall_gives_each_todo_its_share_of_what_is_missing() {
    for (to, both, after_a, alone) in [
        ((0.8, 0.8), 0.92, 0.12, 0.30),
        ((0.8, 0.6), 0.84, 0.04, 0.10),
    ] {
        near(level_of(&two_one_offs(to, &["a", "b"]), "goal"), both);
        near(gain_of(&two_one_offs(to, &["a"]), "b"), after_a);
        near(gain_of(&two_one_offs(to, &[]), "b"), alone);
    }
}

/// A 7-day chore passed on day 1, its goal "plants" judged 0.6 on day 8, when it was due, and
/// said to reach 0.95 once done. `passed` is a later pass; the root is the goal, beside a second
/// goal at 0.8 where `beside` is true.
fn chore(passed: Option<u32>, beside: bool) -> Vec<TodoEvent> {
    let body = fpl::mk_curve(vec![
        CurvePoint {
            at: fpl::instant_of(at(1)),
            value: 1.0,
            label: String::new(),
        },
        CurvePoint {
            at: fpl::instant_of(at(8)),
            value: 0.0,
            label: String::new(),
        },
    ])
    .expect("a curve");
    let course = fpl::mk_recur(
        "water".to_owned(),
        fpl::instant_of(at(1)),
        body.clone(),
        body,
    )
    .expect("a recurrence");
    let mut events = vec![
        judged("plants", 0.9, 1),
        record_at("todo", "water", course, 1),
        mk_tended::<Record>("water", at(1), "ada", "").expect("tended"),
        effects("water", open_moves(vec![("plants", gain(0.95))])),
        judged("plants", 0.6, 8),
        if beside {
            root(&["plants", "other"])
        } else {
            root(&["plants"])
        },
    ];
    if beside {
        events.push(judged("other", 0.8, 1));
    }
    events.extend(
        passed.map(|day| mk_tended::<Record>("water", at(day), "ada", "").expect("tended")),
    );
    events
}

/// Section 3's table: the goal's level and the chore's gain at each age, alone and beside a goal at
/// 0.8. Ages 0 and 3 are a second pass on day 20 and day 17, read on day 20; the others are the
/// first pass read 7, 8, 10 and 14 days on.
#[test]
fn a_chore_gains_more_each_day_it_is_late() {
    let rows = [
        (Some(20), 20, 0.950, 0.000, 0.000),
        (Some(17), 20, 0.800, 0.132, 0.079),
        (None, 8, 0.600, 0.303, 0.225),
        (None, 9, 0.550, 0.340, 0.262),
        (None, 11, 0.450, 0.415, 0.343),
        (None, 15, 0.250, 0.505, 0.445),
    ];
    for (passed, day, level, alone, beside) in rows {
        let (one, two) = (
            trial(store(2, chore(passed, false)), day),
            trial(store(3, chore(passed, true)), day),
        );
        near(level_of(&one, "plants"), level);
        near(gain_of(&one, "water"), alone);
        near(gain_of(&two, "water"), beside);
    }
}

/// The two one-offs on a goal judged 0.5 (`a` to 0.8, `b` to 0.6) and the chore of a goal "plants",
/// under one root over both goals.
fn three_todos() -> Vec<(Hash, Envelope)> {
    let mut events = chore(None, false);
    events.extend([
        judged("goal", 0.5, 1),
        record("todo", "a", fpl::mk_absent()),
        record("todo", "b", fpl::mk_absent()),
        root(&["plants", "goal"]),
        effects("a", open_moves(vec![("goal", gain(0.8))])),
        effects("b", open_moves(vec![("goal", gain(0.6))])),
    ]);
    store(4, events)
}

/// The store of `three_todos` read on day 10, three days after the chore was due. Today's reading
/// holds each done level for all 32 days and reads the chore as no more than its stated move; the
/// links let it rise as it ages.
#[test]
fn the_links_rank_the_late_chore_above_the_one_offs_that_today_ranks_it_below() {
    let trial = trial(three_todos(), 10);
    let order = |price: fn(&Trial, &str) -> f64| {
        let mut todos = ["a", "b", "water"];
        todos.sort_by(|x, y| price(&trial, x).total_cmp(&price(&trial, y)));
        todos
    };
    let today = |trial: &Trial, todo: &str| match trial.today[&id(todo)].price {
        Price::Open(price) => price,
        Price::Missed => panic!("a missed price"),
    };
    let links = |trial: &Trial, todo: &str| trial.by_links[&id(todo)].price();
    assert_eq!(order(today), ["a", "b", "water"]);
    assert_eq!(order(links), ["water", "a", "b"]);
    assert_eq!(
        trial.counts().to_string(),
        "open 3; priced today 3, by links 3; chores 1 (priced today 1, by links 1)\n\
         rank: same 0, up 1, down 2; largest move up 2, down 1\n\
         chores: up 1, down 0, same 0\n\
         goals read below their judged level now 1\n\
         numbers typed over 3 open todos: today 6 (mean 2.00), links 4 (mean 1.33)"
    );
}

/// With no spread no draw moves a level, so each reading keeps its first row and all of its top ten
/// in every draw.
#[test]
fn a_jitter_of_no_spread_keeps_every_row_in_every_draw() {
    let draws = NonZeroU32::new(5).expect("five");
    let jitter = Jitter::new(0.0, draws, 7).expect("a spread");
    let held = studied(three_todos(), 10, |study| study.jittered(&jitter)).expect("rows");
    for reading in [&held.today, &held.links] {
        assert_eq!(reading.first(), 5);
        assert_eq!(reading.kept(), [3; 5]);
    }
}
