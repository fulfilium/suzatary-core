//! A worked example of the pricing of todos by situations, read through the real path: records and
//! effects in a store, the fold, and the Prodrome's plan. The prices are the plan's, to the fifth
//! digit, and the one list orders by them.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::change::mk_change;
use prodrome_data::event::{Hash, TodoId, seal_hash};
use prodrome_data::genesis::mk_genesis;
use prodrome_data::level::{Level, Likelihood, Share};
use prodrome_data::literal::Datetime;
use prodrome_data::moves::{Bound, Move, mk_outcome};
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::{Prodrome, weighted_power_mean};
use prodrome_fpl::plan::{HORIZON, PLAN_EXPONENT};
use prodrome_reading::groups::{Located, located};
use prodrome_term::fpl;
use prodrome_term::term::Term;
use prodrome_todo::event::{Effects, mk_cancelled, mk_completed, mk_effects_revised};
use prodrome_todo::group::{Edge, Group};
use suzatary_base::chains::ChainName;
use suzatary_base::zone::{Moment, Zone};
use suzatary_plan::listed::{Composition, Listed, Root, Store, Urgency, listed};
use suzatary_plan::priced::{self, Objective, Price};
use suzatary_plan::wait::Kept;
use suzatary_record::moves;
use suzatary_record::record::{Envelope, MarkupSource, Record, TodoEvent, mk_authored, stored};
use suzatary_record::wire::Does;
use suzatary_signatures::believed::Preview;
use suzatary_signatures::chain_set::Read;

pub(crate) fn at(day: u32) -> Datetime {
    Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant")
}

pub(crate) fn record(kind: &str, id: &str, spec: Term) -> TodoEvent {
    record_at(kind, id, spec, 1)
}

/// The record of `id` as written on `day`.
pub(crate) fn record_at(kind: &str, id: &str, spec: Term, day: u32) -> TodoEvent {
    mk_authored(
        id,
        at(day),
        "ada",
        kind,
        at(1),
        MarkupSource::escaped(&format!("Do {id}")),
        spec,
        vec![],
        "",
        MarkupSource::empty(),
        None,
        vec![],
        vec![],
        "",
    )
    .expect("a record")
}

pub(crate) fn level(value: f64) -> Level {
    Level::new(value).expect("a level")
}

/// A move that closes `share` of what the situation still lacks.
pub(crate) fn gain(share: f64) -> Move {
    Move {
        bound: Bound::Closes {
            share: Share::new(share).expect("a share"),
        },
        likelihood: Likelihood::CERTAIN,
    }
}

pub(crate) fn id(name: &str) -> TodoId {
    TodoId::new(name).expect("an id")
}

pub(crate) fn situation(name: &str, value: f64) -> TodoEvent {
    record("situation", name, fpl::mk_flat(value).expect("a flat"))
}

pub(crate) fn component(name: &str, p: f64, edges: Vec<Edge>) -> TodoEvent {
    let group = Group::new(p, edges).expect("a group");
    record("todo", name, group.term().clone())
}

pub(crate) fn effects(todo: &str, effects: Effects) -> TodoEvent {
    mk_effects_revised::<Record>(todo, at(2), "ada", effects, "moves").expect("effects")
}

pub(crate) fn open_moves(moves: Vec<(&str, Move)>) -> Effects {
    Effects::Open {
        moves: moves.into_iter().map(|(s, m)| (id(s), m)).collect(),
    }
}

/// Section 4's store: the root "all of" over `system` (the backlog and the gate) and `paperwork`
/// (the filing, at the offset 0.5), and the todos `a`, `b`, `f` and `n`. `f` is due on day 7.
fn example() -> Vec<(Hash, Envelope)> {
    world(7, 0.5, 0.8)
}

/// The example's store begun by the genesis of `seed`, with the backlog at `backlog` and the
/// todo `a` closing `share` of what it lacks.
fn world(seed: u128, backlog: f64, share: f64) -> Vec<(Hash, Envelope)> {
    let begun = Envelope::Genesis(mk_genesis("todos", &format!("{seed:032x}")).expect("a genesis"));
    let home = seal_hash(&begun);
    let mut objects = vec![(home, begun)];
    let records = [
        situation("backlog", backlog),
        situation("gate", 0.8),
        situation("filing", 0.6),
        component(
            "system",
            -4.0,
            vec![Edge::to(id("backlog")), Edge::to(id("gate"))],
        ),
        component(
            "paperwork",
            -4.0,
            vec![Edge {
                offset: 0.5,
                ..Edge::to(id("filing"))
            }],
        ),
        component(
            "root",
            -4.0,
            vec![Edge::to(id("system")), Edge::to(id("paperwork"))],
        ),
        record("todo", "a", fpl::mk_absent()),
        record("todo", "b", fpl::mk_absent()),
        record("todo", "f", fpl::mk_absent()),
        record("todo", "n", fpl::mk_absent()),
    ];
    for event in records {
        let change = Envelope::Change(mk_change(home, vec![], stored(event)).expect("a change"));
        objects.push((seal_hash(&change), change));
    }
    let due = mk_outcome(gain(1.0), level(0.1)).expect("an outcome");
    let mut preview = Preview::of(objects).expect("a history");
    for event in [
        effects("a", open_moves(vec![("backlog", gain(share))])),
        effects(
            "b",
            open_moves(vec![("backlog", gain(0.2)), ("gate", gain(1.0))]),
        ),
        effects(
            "f",
            Effects::Due {
                deadline: at(7),
                moves: BTreeMap::from([(id("filing"), due)]),
            },
        ),
    ] {
        preview.ahead(event).expect("written ahead");
    }
    preview.objects().to_vec()
}

pub(crate) fn chain() -> ChainName {
    ChainName::new("roadmap").expect("a slug")
}

/// The price of each priced todo of `objects` on day `day`.
fn prices(objects: Vec<(Hash, Envelope)>, day: u32) -> BTreeMap<String, Price> {
    let chain = chain();
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), objects)]);
    let set = read.set(at(day));
    let entries = set.entries(&chain).expect("it reads");
    let env = set.env(&chain).expect("it reads").expect("an env");
    priced::prices(&priced::Rows::new(&entries, &env), set.instant())
        .into_iter()
        .map(|(todo, priced)| (todo.as_str().to_owned(), priced.price))
        .collect()
}

fn open(price: &Price) -> f64 {
    match price {
        Price::Open(value) => *value,
        Price::Missed => panic!("a missed price"),
    }
}

/// The lines that the todo page draws of a goal are the plan's: at now they give the levels beside
/// them, and over the plan's days the mean of the root's line with nothing done, divided by the mean
/// of its line with the todo done, is the price that the list prints as the gain, for a todo whose
/// moves are certain and in no conflict, as all are here (the Prodrome's law 262).
#[test]
fn the_lines_of_the_goals_give_the_printed_gain() {
    let chain = chain();
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), example())]);
    let set = read.set(at(2));
    let rows = set.entries(&chain).expect("it reads");
    let env = set.env(&chain).expect("it reads").expect("an env");
    let now = set.instant();
    let row = |name: &str| rows.iter().find(|row| row.key == id(name)).expect("a row");
    let line = |goal: &str, done: &BTreeSet<Located>, day: u32| {
        let to = now + chrono::Duration::days(i64::from(day));
        let past = |_| env.clone();
        let knots = set.level_series(&chain, &rows, (row(goal), done), (now, to), past);
        knots.expect("reads").last().and_then(|knot| knot.value)
    };
    let mean = |done: &BTreeSet<Located>| {
        let days = HORIZON.iter().filter_map(|&day| {
            Some((0.1f64.powf(f64::from(day) / 32.0), line("root", done, day)?))
        });
        weighted_power_mean(days, PLAN_EXPONENT).expect("the root counts")
    };
    let stores = set.stores_of_rows(&chain, &rows).expect("it reads");
    let moment = Moment {
        at: at(2),
        zone: Zone::UTC,
    };
    let left = BTreeSet::new();
    for (todo, price) in prices(example(), 2) {
        let done = BTreeSet::from([located(row(&todo))]);
        assert!((open(&price) - mean(&left) / mean(&done)).abs() < 1e-9);
        let works = moves::shown_of(&rows, &id(&todo), moment, &stores).expect("reads");
        for does in works.iter().flat_map(|work| &work.goals) {
            let at_now = |done| line(&does.goal, done, 0);
            assert_eq!((does.now, does.done), (at_now(&left), at_now(&done)));
            // The deadline is five days on, and nothing else changes a level after it.
            assert_eq!(
                does.left,
                does.missed.and_then(|_| line(&does.goal, &left, 6))
            );
        }
    }
}

/// Section 4's table, to the fifth digit: `a` 0.80561, `b` 0.88553 and `f` 0.94011, against the
/// plan as it is. `n` moves nothing and has no price.
#[test]
fn the_worked_example_prices_each_todo_against_the_plan() {
    let priced = prices(example(), 3);
    let five = |name: &str| format!("{:.5}", open(&priced[name]));
    assert_eq!(five("a"), "0.80561");
    assert_eq!(five("b"), "0.88553");
    assert_eq!(five("f"), "0.94011");
    assert!(!priced.contains_key("n"));
}

/// The list orders the todos by price, so a todo that moves nothing comes last.
#[test]
fn the_list_orders_by_price_and_a_todo_that_moves_nothing_comes_last() {
    let chain = chain();
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), example())]);
    let stores = [Store {
        chain: &chain,
        kept: Kept::Public,
    }];
    let rows = listed(&read.set(at(3)), &stores, &Objective::Own, Zone::UTC).rows;
    let todos: Vec<(&str, &Urgency)> = rows
        .iter()
        .filter(|row| matches!(row.composition, Composition::Leaf))
        .map(|row| (row.row.id.as_str(), &row.reading))
        .collect();
    let order: Vec<&str> = todos.iter().map(|(id, _)| *id).collect();
    assert_eq!(order, ["a", "b", "f", "n"]);
    assert_eq!(todos[3].1, &Urgency::Unpriced);
}

/// A todo whose deadline has passed has no price and stays in the list as a missed row.
#[test]
fn a_todo_past_its_deadline_is_missed() {
    assert_eq!(prices(example(), 9)["f"], Price::Missed);
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(48))]

    /// Under the root of one store, each row of that store reads the price that the default list
    /// gives it, and each row of the other store, which the objective does not reach, reads
    /// outside this objective and keeps its price under its own root.
    #[test]
    fn under_one_stores_root_its_rows_read_as_by_default_and_the_other_reads_outside(
        backlogs in (0.1..0.9f64, 0.1..0.9f64),
        shares in (0.1..1.0f64, 0.1..1.0f64),
        day in 1u32..10,
        chosen in 0usize..2,
    ) {
        let names = [chain(), ChainName::new("upkeep").expect("a slug")];
        let read = Read::of_objects([
            (names[0].clone(), Untrusted::none(), world(7, backlogs.0, shares.0)),
            (names[1].clone(), Untrusted::none(), world(8, backlogs.1, shares.1)),
        ]);
        let set = read.set(at(day));
        let stores: Vec<Store<'_>> = names
            .iter()
            .map(|chain| Store { chain, kept: Kept::Public })
            .collect();
        let genesis = set.home(&names[chosen]).expect("it reads").expect("a genesis");
        let objective = Objective::Under((Prodrome::Genesis(genesis), id("root")));
        let default = listed(&set, &stores, &Objective::Own, Zone::UTC).rows;
        let under = listed(&set, &stores, &objective, Zone::UTC).rows;
        proptest::prop_assert_eq!(default.len(), under.len());
        for under in &under {
            let default = default
                .iter()
                .find(|row| row.chain == under.chain && row.row.id == under.row.id)
                .expect("the same rows");
            proptest::prop_assert_eq!(&default.reading, &under.own_root);
            if !matches!(default.composition, Composition::Leaf) || default.moves.is_empty() {
                continue;
            }
            if under.chain == names[chosen] {
                proptest::prop_assert_eq!(&default.reading, &under.reading);
            } else {
                proptest::prop_assert_eq!(&under.reading, &Urgency::Outside);
            }
        }
    }
}

/// A group written with no term keeps the term it had, because a record with no term adds no
/// piece to the function, so the list and the plan read it as a group. A group emptied of its
/// members is written `Flat(1.0)` instead, and once the root drops it, it is an action to both and
/// the store keeps its one root.
#[test]
fn a_group_emptied_and_dropped_is_an_action_to_the_list_and_the_plan() {
    let begun = Envelope::Genesis(mk_genesis("todos", &format!("{:032x}", 9)).expect("a genesis"));
    let home = seal_hash(&begun);
    let mut preview = Preview::of(vec![(home, begun)]).expect("a history");
    let writes = [
        situation("backlog", 0.5),
        record("todo", "a", fpl::mk_absent()),
        record("todo", "m1", fpl::mk_absent()),
        record("todo", "m2", fpl::mk_absent()),
        component("child", -4.0, vec![Edge::to(id("m1")), Edge::to(id("m2"))]),
        component(
            "root",
            -4.0,
            vec![Edge::to(id("child")), Edge::to(id("backlog"))],
        ),
        effects("a", open_moves(vec![("backlog", gain(0.8))])),
        mk_completed::<Record>("m1", at(2), "ada", "").expect("completed"),
        mk_completed::<Record>("m2", at(2), "ada", "").expect("completed"),
        record_at("todo", "child", fpl::mk_absent(), 3),
    ];
    for event in writes {
        preview.ahead(event).expect("written ahead");
    }
    let chain = chain();
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), preview.objects().to_vec())]);
    let stores = [Store {
        chain: &chain,
        kept: Kept::Public,
    }];
    let after_absent = listed(&read.set(at(5)), &stores, &Objective::Own, Zone::UTC);
    let component = |name: &str| {
        after_absent.values[0]
            .components
            .iter()
            .any(|value| value.id == name)
    };
    let shown = |listed: &Listed, name: &str| {
        listed
            .rows
            .iter()
            .find(|row| row.row.id == name)
            .expect("a row")
            .composition
            .clone()
    };
    assert!(component("child"), "the plan reads the child as a group");
    assert!(matches!(
        shown(&after_absent, "child"),
        Composition::Group { .. }
    ));

    for event in [
        record_at("todo", "child", fpl::mk_flat(1.0).expect("a flat"), 4),
        record_at(
            "todo",
            "root",
            Group::new(-4.0, vec![Edge::to(id("backlog"))])
                .expect("a group")
                .term()
                .clone(),
            5,
        ),
    ] {
        preview.ahead(event).expect("written ahead");
    }
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), preview.objects().to_vec())]);
    let done = listed(&read.set(at(6)), &stores, &Objective::Own, Zone::UTC);
    assert!(matches!(&done.values[0].root, Root::One(value) if value.id == "root"));
    assert!(done.values[0].components.is_empty());
    assert_eq!(shown(&done, "child"), Composition::Leaf);
    let a = done
        .rows
        .iter()
        .find(|row| row.row.id == "a")
        .expect("a row");
    assert_ne!(a.reading, Urgency::Unpriced);
}

/// The goal `shelves` at 0.5, and two todos past their deadline that it still lacks: `jars`, due on
/// day 7, leaves it at most 0.6, and `labels`, due on day 4, at most 0.45.
fn two_past(then: Option<TodoEvent>) -> Vec<(Hash, Envelope)> {
    let begun = Envelope::Genesis(mk_genesis("todos", &format!("{:032x}", 9)).expect("a genesis"));
    let mut preview = Preview::of(vec![(seal_hash(&begun), begun)]).expect("a history");
    let due = |todo: &str, day: u32, missed: f64| {
        let moves = mk_outcome(gain(0.4), level(missed)).expect("an outcome");
        effects(
            todo,
            Effects::Due {
                deadline: at(day),
                moves: BTreeMap::from([(id("shelves"), moves)]),
            },
        )
    };
    let events = [
        situation("shelves", 0.5),
        record("todo", "jars", fpl::mk_absent()),
        record("todo", "labels", fpl::mk_absent()),
        due("jars", 7, 0.6),
        due("labels", 4, 0.45),
    ];
    for event in events.into_iter().chain(then) {
        preview.ahead(event).expect("written ahead");
    }
    preview.objects().to_vec()
}

/// Where `shelves` stands on day 9 in "How things stand", and what each open past todo says of it.
fn standing(objects: Vec<(Hash, Envelope)>) -> (Option<f64>, Vec<Does>) {
    let chain = chain();
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), objects)]);
    let set = read.set(at(9));
    let rows = set.entries(&chain).expect("it reads");
    let goal = rows.iter().find(|row| row.key == id("shelves"));
    let levels = set.levels(&chain, &rows).expect("it reads");
    let stands = goal.and_then(|goal| levels.value(goal).expect("it is linked"));
    let stores = set.stores_of_rows(&chain, &rows).expect("it reads");
    let moment = Moment {
        at: at(9),
        zone: Zone::UTC,
    };
    let does = ["jars", "labels"].iter().flat_map(|todo| {
        moves::shown_of(&rows, &id(todo), moment, &stores)
            .expect("reads")
            .into_iter()
            .flat_map(|work| work.goals)
    });
    (stands, does.collect())
}

/// The level that a past row prints after "if not" is the goal's own, with every other todo counted:
/// the number beside the goal in "How things stand", whichever todo set the lower ceiling.
#[test]
fn a_past_row_says_if_not_with_the_level_where_its_goal_stands() {
    let (stands, does) = standing(two_past(None));
    let stands = stands.expect("the goal has a level");
    assert_eq!(does.len(), 2);
    for does in does {
        let said = does.looking_back();
        let level = format!("{:.0}% if not", stands * 100.0);
        assert!(
            said.ends_with(&level),
            "{said}, and the goal stands at {level}"
        );
    }
}

/// A past todo that is done late, or cancelled, leaves its goal where it stands: an action done
/// after its deadline is not done for any reading.
#[test]
fn a_past_todo_done_late_or_cancelled_leaves_its_goal_where_it_stands() {
    let (stands, _) = standing(two_past(None));
    for todo in ["jars", "labels"] {
        let done = mk_completed::<Record>(todo, at(8), "ada", "").expect("a completion");
        assert_eq!(standing(two_past(Some(done))).0, stands, "{todo} done late");
        let cancelled = mk_cancelled::<Record>(todo, at(8), "ada", "").expect("a cancel");
        assert_eq!(
            standing(two_past(Some(cancelled))).0,
            stands,
            "{todo} cancelled"
        );
    }
}
