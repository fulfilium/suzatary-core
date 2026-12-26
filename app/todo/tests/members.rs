//! The members of a group as `members::recompose` writes them: a todo that two groups name is
//! priced as the whole tree reads it, a weight and an offset read back as they were written, and a
//! new subtodo changes no edge before it.

use prodrome_data::event::TodoId;
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl;
use prodrome_reading::view::Standing;
use prodrome_term::fpl::PRIORITY_POWER;
use prodrome_term::term::Term;
use prodrome_todo::group::{ALL_OF, Edge, Group, Referent};
use proptest::prelude::*;
use suzatary_base::capability::Parses;
use suzatary_base::zone::{Moment, Zone};
use suzatary_record::level::refs;
use suzatary_record::record::{Authored, MarkupSource, TodoEvent, mk_authored};
use suzatary_record::todo::{Cycle, Patch, Price, TodoFields, TodoPatch};
use suzatary_signatures::believed::Preview;
use suzatary_todo::authoring::{NewTodo, build_subtodo, update_todo};
use suzatary_todo::calibration::between;
use suzatary_todo::held::Held;
use suzatary_todo::members::recompose;
use suzatary_todo::waits::Waits;

fn at(day: u32) -> Datetime {
    Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant")
}

fn flat(value: f64) -> Term {
    fpl::mk_flat(value).expect("a flat")
}

fn authored(id: &str, spec: Term) -> Authored {
    authored_at(id, spec, at(1))
}

fn authored_at(id: &str, spec: Term, moment: Datetime) -> Authored {
    let TodoEvent::Authored(record) = mk_authored(
        id,
        moment,
        "ada",
        "todo",
        moment,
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
    value_at(records, id, at(20))
}

fn value_at(records: &[&Authored], id: &str, now: Datetime) -> f64 {
    let events: Vec<TodoEvent> = records
        .iter()
        .map(|record| TodoEvent::Authored(Box::new((*record).clone())))
        .collect();
    let preview = Preview::chain(&events);
    let (nodes, bodies) = preview.sides();
    let entries =
        prodrome_reading::view::entries(nodes, bodies, now, &Untrusted::none()).expect("a fold");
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

/// The reference and the edge numbers a group can hold.
fn edges() -> impl Strategy<Value = Vec<Edge>> {
    let named = prop::collection::btree_set(("[a-z]{3,8}", any::<bool>()), 1..5);
    let numbers = prop::collection::vec((0.25..4.0_f64, prop_oneof![Just(0.0), 0.0..=1.0_f64]), 5);
    (named, numbers).prop_map(|(named, numbers)| {
        named
            .into_iter()
            .zip(numbers)
            .map(|((name, elsewhere), (weight, offset))| {
                let todo = TodoId::new(&name).expect("an id");
                let member = if elsewhere {
                    let store = TodoId::new("otherstore").expect("a store");
                    Referent::In { store, todo }
                } else {
                    Referent::Here(todo)
                };
                Edge {
                    member,
                    weight,
                    offset,
                }
            })
            .collect()
    })
}

fn groups() -> impl Strategy<Value = Group> {
    (-32.0..=0.0_f64, edges())
        .prop_map(|(exponent, edges)| Group::new(exponent, edges).expect("a group"))
}

fn spec_of(event: &TodoEvent) -> &Term {
    let TodoEvent::Authored(record) = event else {
        panic!("an Authored")
    };
    &record.payload.spec
}

fn held(records: &[TodoEvent], day: u32) -> Held {
    let chain = Preview::chain(records);
    Held::read(chain.sides(), "work", at(day), &Untrusted::default()).expect("the group")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// A new subtodo is one more edge of the same group, and removing it gives the group back.
    #[test]
    fn a_subtodo_is_one_more_edge_of_the_same_group(group in groups()) {
        let work = TodoEvent::Authored(Box::new(authored("work", group.term().clone())));
        let new = NewTodo {
            todo: "newchild1".to_owned(),
            fields: TodoFields {
                body: "Water the ferns".to_owned(),
                rationale: String::new(),
                kind: "todo".to_owned(),
                category: String::new(),
                price: None,
                detail: String::new(),
                waiting_on: String::new(),
            },
            source: None,
            subtodos: Vec::new(),
        };
        let now = Moment { at: at(2), zone: Zone::UTC };
        let (_, grown) = build_subtodo(
            &new,
            &held(std::slice::from_ref(&work), 2),
            &fpl::Stores::new(),
            now,
            "ada",
            &Waits::empty("life"),
            &Parses,
        )
        .expect("a subtodo");
        let child = Edge::to(TodoId::new("newchild1").expect("an id"));
        let expected = group.with(vec![child.clone()]).expect("one more edge");
        prop_assert_eq!(Group::of_term(spec_of(&grown)), Some(expected));

        let shrunk = recompose(
            &held(&[work, grown], 3),
            &[],
            &[child.member],
            &Patch::Keep,
            &fpl::Stores::new(),
            at(3),
            "ada",
        )
        .expect("a removal");
        prop_assert_eq!(Group::of_term(spec_of(&shrunk)), Some(group));
    }
}

/// A price of its own keeps bare members, and is refused where it would drop an edge's numbers.
#[test]
fn a_price_never_takes_the_members_of_a_group() {
    let priced = |edges: Vec<Edge>| {
        let group = Group::new(ALL_OF, edges).expect("a group");
        let work = TodoEvent::Authored(Box::new(authored("work", group.term().clone())));
        let edit = TodoPatch {
            price: Patch::Set(Price::Periodic(Cycle {
                days: 7,
                from_percent: 90,
                to_percent: 40,
            })),
            rationale: Patch::Set("It is late".to_owned()),
            ..TodoPatch::default()
        };
        let now = Moment {
            at: at(2),
            zone: Zone::UTC,
        };
        update_todo(
            &held(&[work], 2),
            &edit,
            now,
            "ada",
            &Waits::empty("life"),
            "",
            &Parses,
        )
    };
    let bare = priced(vec![edge("chore", 2.0, 0.0), edge("flight", 1.0, 0.0)]).expect("a price");
    assert_eq!(
        refs(spec_of(&bare)).into_iter().collect::<Vec<_>>(),
        ["chore", "flight"]
    );
    let refused = priced(vec![edge("chore", 1.0, 0.2)]).expect_err("an offset has no place");
    assert!(
        refused.message().contains("offsets"),
        "{}",
        refused.message()
    );
}

/// A shift of the grammar's longest span, either way, and a window of it, read at an instant beside
/// each end of the axis: every reading is a number, where the evaluator once panicked on a sum that
/// left the calendar.
#[test]
fn a_shift_of_the_longest_span_prices_beside_both_ends_of_the_axis() {
    let longest = chrono::Duration::microseconds(i64::MAX);
    let ends = [
        Datetime::new(1, 1, 2, 12, 0, 0, 0).expect("the start of the axis"),
        Datetime::new(9999, 12, 30, 12, 0, 0, 0).expect("the end of the axis"),
    ];
    let terms = [
        fpl::mk_shift(longest, flat(0.5)).expect("a shift forward"),
        fpl::mk_shift(-longest, flat(0.5)).expect("a shift back"),
        fpl::mk_within(longest, PRIORITY_POWER, flat(0.5)).expect("a window"),
    ];
    for term in terms {
        for end in &ends {
            let far = authored_at("far", term.clone(), *end);
            let read = value_at(&[&far], "far", *end);
            assert!(
                (read - 0.5).abs() < f64::EPSILON,
                "{term:?} at {end:?}: {read}"
            );
        }
    }
}
