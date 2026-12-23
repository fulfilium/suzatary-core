//! The members of a group as `members::recompose` writes them: a todo that two groups name is
//! priced as the whole tree reads it, and a weight and an offset read back as they were written.

use prodrome_data::event::TodoId;
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl;
use prodrome_reading::view::Standing;
use prodrome_term::term::Term;
use prodrome_todo::group::{ALL_OF, Edge, Group, Referent};
use suzatary_record::record::{Authored, MarkupSource, TodoEvent, mk_authored};
use suzatary_record::todo::Patch;
use suzatary_signatures::believed::Preview;
use suzatary_todo::calibration::between;
use suzatary_todo::held::Held;
use suzatary_todo::members::recompose;

fn at(day: u32) -> Datetime {
    Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant")
}

fn flat(value: f64) -> Term {
    fpl::mk_flat(value).expect("a flat")
}

fn authored(id: &str, spec: Term) -> Authored {
    let TodoEvent::Authored(record) = mk_authored(
        id,
        at(1),
        "ada",
        "todo",
        at(1),
        MarkupSource::escaped(&format!("Do {id}")),
        spec,
        vec!["why".to_owned()],
        "",
        MarkupSource::empty(),
        None,
        vec![],
        vec![],
        "",
    )
    .expect("a record") else {
        panic!("an Authored")
    };
    *record
}

fn edge(member: &str, weight: f64, offset: f64) -> Edge {
    Edge {
        member: Referent::Here(TodoId::new(member).expect("an id")),
        weight,
        offset,
    }
}

/// `group` revised to hold `edges` as a group at the exponent "all of", on day 2.
fn grouped(group: &Authored, edges: &[Edge]) -> Authored {
    let events = [TodoEvent::Authored(Box::new(group.clone()))];
    let chain = Preview::chain(&events);
    let held = Held::read(
        chain.sides(),
        group.todo.as_str(),
        at(2),
        &Untrusted::default(),
    )
    .expect("the group");
    let TodoEvent::Authored(revised) = recompose(
        &held,
        edges,
        &[],
        &Patch::Set(ALL_OF),
        &fpl::Stores::new(),
        at(2),
        "ada",
    )
    .expect("a recomposition") else {
        panic!("an Authored")
    };
    *revised
}

/// The value the core reads for `id`, over a chain of `records`.
fn value_of(records: &[&Authored], id: &str) -> f64 {
    let events: Vec<TodoEvent> = records
        .iter()
        .map(|record| TodoEvent::Authored(Box::new((*record).clone())))
        .collect();
    let preview = Preview::chain(&events);
    let (nodes, bodies) = preview.sides();
    let entries =
        prodrome_reading::view::entries(nodes, bodies, at(20), &Untrusted::none()).expect("a fold");
    let entry = entries
        .iter()
        .find(|entry| entry.key.as_str() == id)
        .expect("the todo is read");
    match entry.price.standing() {
        Standing::Value(Some(value)) => *value,
        other => panic!("{id} has no value: {other:?}"),
    }
}

/// The value of a closed term, as the kernel reads it.
fn kernel_value(term: &Term) -> f64 {
    let now = fpl::instant_of(at(20));
    let stores = fpl::Stores::new();
    match fpl::link_term(term, &fpl::Prodrome::Legacy, &stores).at(now) {
        fpl::Standing::Term(closed) => {
            fpl::fulfillment(closed, now, &fpl::Env::new()).expect("the term has a value")
        }
        other => panic!("the term does not link: {other:?}"),
    }
}

#[test]
fn a_todo_in_two_groups_is_priced_as_the_whole_tree_reads_it() {
    let chore = authored("chore", flat(0.8));
    let flight = authored("flight", flat(0.3));
    let plants = authored("plants", flat(0.6));
    let trip_edges = [edge("chore", 1.0, 0.0), edge("flight", 1.0, 0.25)];
    let home_edges = [edge("chore", 1.0, 0.0), edge("plants", 1.0, 0.5)];
    let trip = grouped(&authored("trip", flat(0.5)), &trip_edges);
    let home = grouped(&authored("home", flat(0.5)), &home_edges);
    let root_edges = [edge("trip", 1.0, 0.0), edge("home", 1.0, 0.0)];
    let root = grouped(&authored("root", flat(0.5)), &root_edges);

    let held = value_of(&[&chore, &flight, &plants, &trip, &home, &root], "root");

    let expanded = |edges: &[Edge], children: Vec<Term>| {
        Group::new(ALL_OF, edges.to_vec())
            .expect("a group")
            .term_with(children)
            .expect("the children of its members")
    };
    let whole = expanded(
        &root_edges,
        vec![
            expanded(&trip_edges, vec![flat(0.8), flat(0.3)]),
            expanded(&home_edges, vec![flat(0.8), flat(0.6)]),
        ],
    );
    assert!((held - kernel_value(&whole)).abs() < 1e-12, "{held}");
}

#[test]
fn an_offset_written_by_recompose_reads_back_equal() {
    let group = grouped(
        &authored("trip", flat(0.5)),
        &[edge("chore", 1.0, 0.3), edge("flight", 1.0, 0.0)],
    );
    let read = Group::of_term(&group.payload.spec).expect("a group");
    let held: Vec<_> = read
        .edges()
        .iter()
        .map(|edge| (edge.member.to_string(), edge.weight, edge.offset))
        .collect();
    assert_eq!(
        held,
        [
            ("chore".to_owned(), 1.0, 0.3),
            ("flight".to_owned(), 1.0, 0.0)
        ]
    );

    let changed = grouped(&group, &[edge("chore", 1.0, 0.1)]);
    let after = Group::of_term(&changed.payload.spec).expect("a group");
    assert_eq!(between(&read, &after).len(), 1, "the offset alone");
}
