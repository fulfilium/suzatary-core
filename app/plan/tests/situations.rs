//! The worked example of `docs/SITUATIONS-PLAN-2026-12-12.md`, section 4, read through the real
//! path: records and effects in a store, the fold, and the Prodrome's plan. The prices are the
//! plan's, to the fifth digit, and the one list orders by them.

use std::collections::BTreeMap;

use prodrome_data::change::mk_change;
use prodrome_data::event::{Hash, TodoId, seal_hash};
use prodrome_data::genesis::mk_genesis;
use prodrome_data::level::{Level, Likelihood};
use prodrome_data::literal::Datetime;
use prodrome_data::moves::{Bound, Move, mk_outcome};
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::{Member, Prodrome, Stores};
use prodrome_reading::groups::{Groups, Moves, Plan, Root};
use prodrome_reading::link;
use prodrome_term::fpl;
use prodrome_term::term::Term;
use prodrome_todo::event::{Effects, mk_completed, mk_effects_revised};
use prodrome_todo::group::{Edge, Group};
use suzatary_base::chains::ChainName;
use suzatary_plan::listed::{Composition, Listed, Store, Urgency, listed};
use suzatary_plan::priced::{self, Objective, Price};
use suzatary_plan::wait::Kept;
use suzatary_record::decoration::records_of;
use suzatary_record::record::{Envelope, MarkupSource, Record, TodoEvent, mk_authored, stored};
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

pub(crate) fn gain(to: f64) -> Move {
    Move {
        bound: Bound::AtLeast { level: level(to) },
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
    world(7, 0.5, 0.9)
}

/// The example's store begun by the genesis of `seed`, with the backlog at `backlog` and the
/// todo `a` moving it to at least `to`.
fn world(seed: u128, backlog: f64, to: f64) -> Vec<(Hash, Envelope)> {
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
        effects("a", open_moves(vec![("backlog", gain(to))])),
        effects(
            "b",
            open_moves(vec![("backlog", gain(0.6)), ("gate", gain(1.0))]),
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
    let held = set.held(&chain).expect("it is held");
    let env = set.env(&chain).expect("it reads").expect("an env");
    let records = records_of(&held.sides.0);
    priced::prices(&priced::Rows::new(&entries, &records, &env), set.instant())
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

/// The list orders the priced todos by price, and a todo that moves no situation stands after
/// them and says so.
#[test]
fn the_list_orders_by_price_and_a_todo_that_moves_nothing_comes_last() {
    let chain = chain();
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), example())]);
    let stores = [Store {
        chain: &chain,
        kept: Kept::Public,
    }];
    let rows = listed(&read.set(at(3)), &stores, &Objective::Own).rows;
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
        to in (0.3..1.0f64, 0.3..1.0f64),
        day in 1u32..10,
        chosen in 0usize..2,
    ) {
        let names = [chain(), ChainName::new("upkeep").expect("a slug")];
        let read = Read::of_objects([
            (names[0].clone(), Untrusted::none(), world(7, backlogs.0, to.0)),
            (names[1].clone(), Untrusted::none(), world(8, backlogs.1, to.1)),
        ]);
        let set = read.set(at(day));
        let stores: Vec<Store<'_>> = names
            .iter()
            .map(|chain| Store { chain, kept: Kept::Public })
            .collect();
        let genesis = set.home(&names[chosen]).expect("it reads").expect("a genesis");
        let objective = Objective::Under((Prodrome::Genesis(genesis), id("root")));
        let default = listed(&set, &stores, &Objective::Own).rows;
        let under = listed(&set, &stores, &objective).rows;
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
        effects("a", open_moves(vec![("backlog", gain(0.9))])),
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
    let after_absent = listed(&read.set(at(5)), &stores, &Objective::Own);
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
    let done = listed(&read.set(at(6)), &stores, &Objective::Own);
    let root = done.values[0].root.as_ref().map(|root| root.id.as_str());
    assert_eq!(root, Some("root"));
    assert!(done.values[0].components.is_empty());
    assert_eq!(shown(&done, "child"), Composition::Leaf);
    let a = done
        .rows
        .iter()
        .find(|row| row.row.id == "a")
        .expect("a row");
    assert_ne!(a.reading, Urgency::Unpriced);
}

/// A store migrated from effects to links holds no effects in force, and the app prices each of
/// its open todos exactly as the library's own reading does: the same plan under the same root,
/// with no moves named.
#[test]
fn a_migrated_store_reads_through_the_app_as_through_the_library() {
    let chain = chain();
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), example())]);
    let before = read.set(at(3));
    let held = link::movers(&before.entries(&chain).expect("it reads"));
    let mut preview = Preview::of(example()).expect("a history");
    let rows = before.entries(&chain).expect("it reads");
    let links = link::link(&rows, at(3), "ada", "links", &held).expect("links");
    let cleared = link::cleared::<Record>(&held, at(3), "ada", "links").expect("cleared");
    for event in links.events.into_iter().chain(cleared) {
        preview.ahead(event).expect("written ahead");
    }
    let migrated = preview.objects().to_vec();
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), migrated.clone())]);
    let set = read.set(at(4));
    let entries = set.entries(&chain).expect("it reads");
    assert!(link::movers(&entries).is_empty());

    let app = prices(migrated, 4);
    let env = set.env(&chain).expect("it reads").expect("an env");
    let home = Prodrome::Genesis(set.home(&chain).expect("it reads").expect("a genesis"));
    let stores = Stores::new().with(
        home.clone(),
        Member {
            env,
            ..Member::default()
        },
    );
    let Root::One(root) = Groups::read(&entries, set.instant(), &stores).root(&home) else {
        panic!("one root");
    };
    let plan = Plan::read_with(
        &entries,
        &(home.clone(), root),
        set.instant(),
        &Moves::of(&entries),
        &stores,
    )
    .expect("a plan");
    let library: BTreeMap<String, f64> = entries
        .iter()
        .filter(|entry| entry.is_open())
        .filter_map(|entry| {
            let price = plan.price(&(home.clone(), entry.key.clone()))?;
            Some((entry.key.as_str().to_owned(), price))
        })
        .collect();
    assert!(
        ["a", "b", "f", "n"]
            .iter()
            .all(|name| library.contains_key(*name))
    );
    assert_eq!(
        app.iter()
            .map(|(todo, price)| (todo.clone(), open(price)))
            .collect::<BTreeMap<_, _>>(),
        library
    );
}
