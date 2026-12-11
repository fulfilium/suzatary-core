//! A store's objectives are todos of the store. The migration of an `objectives.toml` writes the
//! tree it declares, to the last bit, and the fold reads the plan tree from the root's term.

use prodrome_data::change::mk_change;
use prodrome_data::event::{Hash, seal_hash};
use prodrome_data::genesis::mk_genesis;
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::{Delta, instant_of};
use prodrome_fpl::plan::Plan;
use prodrome_reading::groups;
use prodrome_term::fpl;
use prodrome_term::term::{Term, TermF};
use prodrome_todo::event::TodoId;
use prodrome_todo::group::{Edge, Group};
use suzatary_base::chains::ChainName;
use suzatary_plan::grouped::grouped;
use suzatary_plan::listed::{Composition, ListRow, Store, Units, Urgency, listed, todos};
use suzatary_plan::migration::migrated;
use suzatary_plan::objectives::{self, Price};
use suzatary_plan::wait::Kept;
use suzatary_record::decoration::records_of;
use suzatary_record::record::{Envelope, MarkupSource, TodoEvent, mk_authored, stored};
use suzatary_record::todo::plan_value;
use suzatary_signatures::believed::Preview;
use suzatary_signatures::chain_set::Read;
use suzatary_todo::shown::open;

fn at(day: u32) -> Datetime {
    Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant")
}

fn record(id: &str, spec: Term) -> TodoEvent {
    mk_authored(
        id,
        at(1),
        "ada",
        "todo",
        at(1),
        MarkupSource::escaped(&format!("Do {id}")),
        spec,
        vec![],
        "",
        "",
        MarkupSource::empty(),
        None,
        vec![],
        vec![],
        "",
    )
    .expect("a record")
}

fn mean(members: &[&str], p: f64) -> Term {
    let refs = members
        .iter()
        .map(|member| {
            Term::new(TermF::Ref {
                store: None,
                entity: (*member).to_owned(),
            })
        })
        .collect();
    fpl::mk_conj(refs, p).expect("a mean")
}

/// A store of one constant todo for each `(id, fulfillment)`, then `more`.
fn store(todos: &[(&str, f64)], more: Vec<TodoEvent>) -> Vec<(Hash, Envelope)> {
    let begun = Envelope::Genesis(mk_genesis("todos", &format!("{:032x}", 7)).expect("a genesis"));
    let home = seal_hash(&begun);
    let mut objects = vec![(home, begun)];
    for (id, value) in todos {
        let flat = record(id, fpl::mk_flat(*value).expect("a flat"));
        let change = Envelope::Change(mk_change(home, vec![], stored(flat)).expect("a change"));
        objects.push((seal_hash(&change), change));
    }
    let mut preview = Preview::of(objects).expect("a history");
    for event in more {
        preview.ahead(event).expect("written ahead");
    }
    preview.objects().to_vec()
}

fn roadmap() -> ChainName {
    ChainName::new("roadmap").expect("a slug")
}

fn list(objects: Vec<(Hash, Envelope)>, day: u32) -> Vec<ListRow> {
    let chain = roadmap();
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), objects)]);
    let stores = [Store {
        chain: &chain,
        kept: Kept::Public,
        units: Units::Unknown,
    }];
    listed(&read.set(at(day)), &stores).rows
}

fn rows(objects: Vec<(Hash, Envelope)>, day: u32) -> Vec<(String, Urgency)> {
    list(objects, day)
        .into_iter()
        .map(|row| (row.row.id, row.reading))
        .collect()
}

fn priced(percent: &str, group: &str) -> Urgency {
    Urgency::Priced {
        percent: percent.to_owned(),
        groups: vec![group.to_owned()],
    }
}

const TODOS: [(&str, f64); 6] = [
    ("s1", 0.4),
    ("s2", 0.9),
    ("s3", 0.95),
    ("e1", 0.3),
    ("e2", 0.6),
    ("e3", 0.9),
];

/// The prices of the open todos of a store, each as its bits and its objective.
fn prices(objects: Vec<(Hash, Envelope)>) -> Vec<(String, u64, String)> {
    let chain = roadmap();
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), objects)]);
    let set = read.set(at(3));
    let entries = set.entries(&chain).expect("it reads");
    let held = set.held(&chain).expect("it is held");
    let records = records_of(&held.sides.0);
    let env = set.env(&chain).expect("it reads").expect("an env");
    objectives::prices(&open(&entries, &records), &env, set.instant(), &Plan::new())
        .into_iter()
        .filter_map(|(todo, priced)| match priced.price {
            Price::Open(price) => Some((
                todo.as_str().to_owned(),
                price.to_bits(),
                priced
                    .groups
                    .iter()
                    .map(TodoId::as_str)
                    .collect::<Vec<_>>()
                    .join(","),
            )),
            Price::Missed(_) => None,
        })
        .collect()
}

/// The tree the file below declares, written by hand: each objective the mean of its todos at
/// −4, and the root the geometric mean of the objectives weighted by the file's order.
fn declared() -> Vec<TodoEvent> {
    vec![
        record("safety", mean(&["s1", "s2", "s3"], fpl::PRIORITY_POWER)),
        record("ease", mean(&["e1", "e2", "e3"], fpl::PRIORITY_POWER)),
        record("plan", objectives::root(&[("safety", 2), ("ease", 1)])),
    ]
}

/// Six constant todos in two objectives. Each course reads the same at every instant of the
/// plan's horizon, so the mean over the days is that reading, and with every todo done the
/// tree reads 1. The price of `x` is the tree with every other todo done, so its objective
/// reads `m = ((x^-4 + 2) / 3)^(-1/4)`, the other reads 1, and the root, safety weighing 2 and
/// ease 1, reads `m^(2/3)` under safety and `m^(1/3)` under ease:
///
/// | todo | objective | own  | m       | price  |
/// |------|-----------|------|---------|--------|
/// | s1   | safety    | 0.40 | 0.51990 | 0.6466 |
/// | e1   | ease      | 0.30 | 0.39322 | 0.7326 |
/// | e2   | ease      | 0.60 | 0.74540 | 0.9067 |
/// | s2   | safety    | 0.90 | 0.96054 | 0.9735 |
/// | e3   | ease      | 0.90 | 0.96054 | 0.9867 |
/// | s3   | safety    | 0.95 | 0.98187 | 0.9879 |
///
/// The file names e3 nowhere, so the migration puts it under the default, ease. The migrated
/// store prices every todo to the last bit as the store holding the declared tree does.
#[test]
fn a_store_with_objectives_lists_its_todos_by_price() {
    let before = store(&TODOS, Vec::new());
    let genesis = before[0].0;
    let file = format!(
        "genesis = \"{}\"\ndefault = \"ease\"\n\n\
         [[objective]]\nname = \"safety\"\nexponent = -4\ntodos = [\"s1\", \"s2\", \"s3\"]\n\n\
         [[objective]]\nname = \"ease\"\nexponent = -1\ntodos = [\"e1\", \"e2\"]\n",
        genesis.to_hex()
    );
    let chain = roadmap();
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), before.clone())]);
    let set = read.set(at(3));
    let entries = set.entries(&chain).expect("it reads");
    let held = set.held(&chain).expect("it is held");
    let moved = migrated(
        &file,
        &genesis,
        &entries,
        &records_of(&held.sides.0),
        at(2),
        "ada",
    )
    .expect("the file moves");
    assert!(moved.empty.is_empty());
    let after = store(&TODOS, moved.records);
    assert_eq!(prices(after.clone()), prices(store(&TODOS, declared())));

    let listed = rows(after, 3);
    let (objectives, tasks): (Vec<_>, Vec<_>) = listed
        .into_iter()
        .partition(|(id, _)| ["plan", "safety", "ease"].contains(&id.as_str()));
    assert!(
        objectives
            .iter()
            .all(|(_, reading)| *reading == Urgency::Own)
    );
    assert_eq!(
        tasks,
        [
            ("s1".to_owned(), priced("64.66%", "safety")),
            ("e1".to_owned(), priced("73.26%", "ease")),
            ("e2".to_owned(), priced("90.67%", "ease")),
            ("s2".to_owned(), priced("97.35%", "safety")),
            ("e3".to_owned(), priced("98.67%", "ease")),
            ("s3".to_owned(), priced("98.79%", "safety")),
        ]
    );
}

/// The fold reads the tree from the store: two objectives under the root, and a todo that no
/// objective names keeps its own reading and prices nothing. Without e3 the ease objective reads
/// `m = ((x^-4 + 1) / 2)^(-1/4)` for the other todo at `x`, so e1's price is `m^(1/3)` at 0.3.
#[test]
fn a_todo_no_objective_names_keeps_its_own_reading() {
    let objects = store(
        &TODOS,
        vec![
            record("safety", mean(&["s1", "s2", "s3"], fpl::PRIORITY_POWER)),
            record("ease", mean(&["e1", "e2"], fpl::PRIORITY_POWER)),
            record("plan", objectives::root(&[("safety", 2), ("ease", 1)])),
        ],
    );
    let listed = rows(objects, 3);
    let reading = |id: &str| {
        listed
            .iter()
            .find(|(row, _)| row == id)
            .map(|(_, reading)| reading.clone())
            .expect("listed")
    };
    assert_eq!(reading("e3"), Urgency::Own);
    assert_eq!(reading("s1"), priced("64.66%", "safety"));
    assert_eq!(reading("e1"), priced("70.88%", "ease"));
}

/// A todo whose deadline has passed is work for no plan: it has no price and stays in the list as
/// the last row, with its reading at the deadline. The plan still reads it there, so it holds its
/// objective down and the other todos of the objective gain little by being done. Its decay ends
/// on day 5 at 0.3.
#[test]
fn a_missed_todo_is_shown_and_not_priced() {
    let late = plan_value(
        &fpl::mk_decay(0.9, 0.3, instant_of(at(5)), Delta::days(4), None).expect("a decay"),
    )
    .expect("form C");
    let objects = store(
        &TODOS,
        vec![
            record("late", late),
            record(
                "safety",
                mean(&["s1", "s2", "s3", "late"], fpl::PRIORITY_POWER),
            ),
            record("ease", mean(&["e1", "e2", "e3"], fpl::PRIORITY_POWER)),
            record("plan", objectives::root(&[("safety", 2), ("ease", 1)])),
        ],
    );
    let listed = rows(objects, 8);
    let tasks: Vec<_> = listed
        .iter()
        .filter(|(id, _)| !["plan", "safety", "ease"].contains(&id.as_str()))
        .collect();
    let (last, priced_rows) = tasks.split_last().expect("rows");
    assert_eq!(
        **last,
        (
            "late".to_owned(),
            Urgency::Missed {
                at_deadline: Some("30.00%".to_owned()),
                groups: vec!["safety".to_owned()],
            }
        )
    );
    assert!(
        priced_rows
            .iter()
            .all(|(_, reading)| matches!(reading, Urgency::Priced { .. }))
    );
    assert!(priced_rows.contains(&&("s1".to_owned(), priced("95.71%", "safety"))));
}

/// The Prodrome's `groups::Plan` prices a store of `Mean` groups as `objectives::prices` does, to
/// the last bit, with offsets on a leaf and on a group. It reads no `Conj`, so this crate keeps its
/// own reading; this keeps them in step.
#[test]
fn the_prodromes_plan_prices_a_store_of_means_as_objectives_do() {
    let group = |exponent: f64, members: &[(&str, f64, f64)]| {
        let edges = members
            .iter()
            .map(|&(member, weight, offset)| Edge {
                weight,
                offset,
                ..Edge::to(TodoId::new(member).expect("an id"))
            })
            .collect();
        Group::new(exponent, edges).expect("a group").term().clone()
    };
    let objects = store(
        &TODOS,
        vec![
            record(
                "safety",
                group(
                    fpl::PRIORITY_POWER,
                    &[("s1", 1.0, 0.0), ("s2", 1.0, 0.3), ("s3", 1.0, 0.0)],
                ),
            ),
            record(
                "ease",
                group(
                    fpl::PRIORITY_POWER,
                    &[("e1", 1.0, 0.0), ("e2", 1.0, 0.0), ("e3", 1.0, 0.0)],
                ),
            ),
            record(
                "plan",
                group(0.0, &[("safety", 2.0, 0.0), ("ease", 1.0, 0.5)]),
            ),
        ],
    );
    let chain = roadmap();
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), objects.clone())]);
    let set = read.set(at(3));
    let entries = set.entries(&chain).expect("it reads");
    let env = set.env(&chain).expect("it reads").expect("an env");
    let plan = groups::Plan::read(&entries, &env, set.instant()).expect("a plan");
    let ours = prices(objects);
    assert_eq!(ours.len(), TODOS.len());
    for (todo, bits, _) in ours {
        let theirs = plan
            .price(&TodoId::new(&todo).expect("an id"))
            .expect("a price");
        assert_eq!(theirs.to_bits(), bits, "the price of {todo}");
    }
}

/// The three groups of a store, whose root is named `root`: safety and ease under it.
fn groups(root: &str) -> Vec<TodoEvent> {
    vec![
        record("safety", mean(&["s1", "s2", "s3"], fpl::PRIORITY_POWER)),
        record("ease", mean(&["e1", "e2", "e3"], fpl::PRIORITY_POWER)),
        record(root, objectives::root(&[("safety", 2), ("ease", 1)])),
    ]
}

/// The root is the one group that no group names, whatever its id. Two such groups give no root,
/// so the store prices nothing and each todo keeps its own reading.
#[test]
fn the_root_is_the_one_group_no_group_names() {
    let priced = |objects| {
        rows(objects, 3)
            .into_iter()
            .filter(|(_, reading)| matches!(reading, Urgency::Priced { .. }))
            .count()
    };
    assert_eq!(priced(store(&TODOS, groups("everything"))), TODOS.len());
    let mut two_roots = groups("everything");
    two_roots.pop();
    assert_eq!(priced(store(&TODOS, two_roots)), 0);
}

/// A todo that recurs is late past its deadline and never missed, so it keeps its price. Its
/// term holds a deadline that ended on day 5.
#[test]
fn a_recurring_todo_past_its_deadline_keeps_its_price() {
    let deadline =
        fpl::mk_decay(0.9, 0.3, instant_of(at(5)), Delta::days(4), None).expect("a decay");
    let weekly = fpl::mk_periodic(Delta::days(7), instant_of(at(1)), deadline).expect("a cycle");
    let objects = store(
        &TODOS,
        vec![
            record("chore", weekly),
            record(
                "safety",
                mean(&["s1", "s2", "s3", "chore"], fpl::PRIORITY_POWER),
            ),
            record("ease", mean(&["e1", "e2", "e3"], fpl::PRIORITY_POWER)),
            record("plan", objectives::root(&[("safety", 2), ("ease", 1)])),
        ],
    );
    let chore = rows(objects, 8)
        .into_iter()
        .find(|(id, _)| id == "chore")
        .map(|(_, reading)| reading);
    assert!(matches!(chore, Some(Urgency::Priced { .. })), "{chore:?}");
}

/// A todo that two groups name is priced under both, in id order, and the grouped list shows it
/// under each.
#[test]
fn a_todo_in_two_groups_names_both_and_stands_under_each() {
    let mut objects = groups("plan");
    objects[1] = record("ease", mean(&["e1", "e2", "e3", "s1"], fpl::PRIORITY_POWER));
    let listed = list(store(&TODOS, objects), 3);
    let both = listed
        .iter()
        .find(|row| row.row.id == "s1")
        .expect("listed");
    assert!(matches!(
        &both.reading,
        Urgency::Priced { groups, .. } if groups == &["ease", "safety"]
    ));
    let mut under: Vec<&str> = grouped(&listed)
        .iter()
        .scan("", |group, placed| {
            if placed.row.composition != Composition::Leaf {
                *group = placed.row.row.id.as_str();
            }
            Some((*group, placed.row.row.id.as_str()))
        })
        .filter(|(_, id)| *id == "s1")
        .map(|(group, _)| group)
        .collect();
    under.sort_unstable();
    assert_eq!(under, ["ease", "safety"]);
}

/// A group's reading and a todo's price are two scales, so the flat list holds the todos alone,
/// ascending in price, and the grouped list shows each group as the heading of its members.
#[test]
fn the_flat_list_holds_todos_and_the_grouped_list_shows_the_groups() {
    let objects = vec![
        record("safety", mean(&["s1", "s2"], fpl::PRIORITY_POWER)),
        record("plan", mean(&["safety", "e1"], fpl::PRIORITY_POWER)),
    ];
    let listed = list(store(&[("s1", 0.4), ("s2", 0.9), ("e1", 0.3)], objects), 3);
    let percent = |row: &ListRow| match &row.reading {
        Urgency::Priced { percent, .. } => percent
            .trim_end_matches('%')
            .parse::<f64>()
            .expect("a number"),
        other => panic!("{other:?}"),
    };
    let flat: Vec<&ListRow> = todos(&listed).collect();
    let mut ids: Vec<&str> = flat.iter().map(|row| row.row.id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(ids, ["e1", "s1", "s2"]);
    assert!(
        flat.windows(2)
            .all(|pair| percent(pair[0]) <= percent(pair[1]))
    );

    let headings: Vec<(&str, usize)> = grouped(&listed)
        .iter()
        .filter(|placed| placed.row.composition != Composition::Leaf)
        .map(|placed| (placed.row.row.id.as_str(), placed.depth))
        .collect();
    assert_eq!(headings, [("plan", 0), ("safety", 1)]);
}
