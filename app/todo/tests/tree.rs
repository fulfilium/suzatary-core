//! The tree's laws: a group of one is its todo; grouping twice by a key is grouping once; a
//! node's value is the fulfillment of its linked term; a todo carries its own standing, on a loop
//! or not linked, instead of a value.

use std::collections::BTreeMap;

use prodrome_data::event::TodoId;
use prodrome_data::level::{Level, Likelihood};
use prodrome_data::literal::Datetime;
use prodrome_data::moves::{Bound, Move};
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl;
use prodrome_reading::view::Standing;
use prodrome_term::fpl::PRIORITY_POWER;
use prodrome_todo::event::{Effects, mk_completed, mk_effects_revised};
use prodrome_todo::group::{Edge, Group};

use prodrome_term::term::Term;
use suzatary_record::record::Entry;

use suzatary_base::tree::{By, Classifier, Members, Monoid, Place, Sections, Segment, Tree};
use suzatary_record::record::{Record, TodoEvent, mk_authored};
use suzatary_signatures::believed::{Believed, Preview};
use suzatary_todo::view::{self, Row};

fn at(day: u32) -> Datetime {
    Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant")
}

fn flat(value: f64) -> Term {
    fpl::mk_flat(value).expect("a flat")
}

fn reference(todo: &str) -> Term {
    fpl::mk_ref(todo.to_owned()).expect("a ref")
}

fn with(own: f64, children: &[&str]) -> Term {
    let mut terms = vec![flat(own)];
    terms.extend(children.iter().map(|c| reference(c)));
    fpl::mk_conj(terms, PRIORITY_POWER).expect("a conj")
}

fn todo(id: &str, spec: Term) -> TodoEvent {
    todo_at(id, spec, at(1))
}

fn todo_at(id: &str, spec: Term, moment: Datetime) -> TodoEvent {
    of_kind("todo", id, spec, moment)
}

fn of_kind(kind: &str, id: &str, spec: Term, moment: Datetime) -> TodoEvent {
    mk_authored(
        id,
        moment,
        "ada",
        kind,
        moment,
        suzatary_record::record::MarkupSource::escaped(&format!("Do {id}")),
        spec,
        vec!["why".to_owned()],
        "",
        suzatary_record::record::MarkupSource::empty(),
        None,
        vec![],
        vec![],
        "",
    )
    .expect("a record")
}

struct Folded {
    entries: Vec<Entry>,
    members: Members,
    sections: Sections,
    now: Datetime,
    functions: BTreeMap<TodoId, Term>,
    env: fpl::Env,
}

fn folded(events: &[TodoEvent]) -> Folded {
    folded_at(events, at(20))
}

fn folded_at(events: &[TodoEvent], now: Datetime) -> Folded {
    let preview = Preview::chain(events);
    let (nodes, bodies) = preview.sides();
    let none = Untrusted::none();
    let entries = prodrome_reading::view::entries(nodes, bodies, now, &none).expect("a fold");
    let by_hash = view::by_hash(preview.objects());
    let members = view::members(&entries, &by_hash);
    let sections = view::sections(&entries, &by_hash);
    let believed = Believed::of(preview.sides(), now, &none).expect("functions");
    Folded {
        functions: believed.functions,
        env: believed.env,
        now,
        entries,
        members,
        sections,
    }
}

impl Folded {
    fn tree(&self, classifier: &Classifier) -> Tree<Row> {
        view::tree(
            &self.entries,
            &self.members,
            classifier,
            &BTreeMap::new(),
            self.now,
            &self.env,
        )
    }
}

fn by(generators: &[By]) -> Classifier {
    generators
        .iter()
        .map(|g| Classifier::by(g.clone()))
        .fold(Classifier::empty(), Classifier::combine)
}

fn todo_node<'a>(tree: &'a Tree<Row>, id: &str) -> &'a Row {
    tree.nodes()
        .into_iter()
        .find(|row| matches!(&row.place, Place::At(Segment::Todo(t)) if t.as_str() == id))
        .expect("the todo is placed")
}

/// A root over two groups, `work` and `home`; a parent with two subtodos (one completed) and a
/// grandchild; `taxes` in no group.
fn household() -> Folded {
    folded(&[
        todo("plan", group(&["work", "home"])),
        todo("work", group(&["permit"])),
        todo("home", group(&["plants"])),
        todo("permit", with(0.4, &["forms", "photos"])),
        todo("forms", with(0.6, &["scan"])),
        todo("photos", flat(0.3)),
        todo("scan", flat(0.5)),
        todo("plants", flat(0.9)),
        todo("taxes", flat(0.55)),
        mk_completed("photos", at(2), "ada", "").expect("a completion"),
    ])
}

#[test]
fn a_group_of_one_is_its_todo() {
    let one = folded(&[todo("alone", flat(0.42))]);
    let tree = one.tree(&by(&[By::Attachment(one.sections.clone()), By::Ancestry]));
    let [section] = tree.children.as_slice() else {
        panic!("one section")
    };
    let [alone] = section.children.as_slice() else {
        panic!("one todo")
    };
    assert_eq!(tree.node.term, alone.node.term);
    assert_eq!(section.node.term, alone.node.term);
    assert_eq!(section.node.worth, Standing::Value(Some(0.42)));
    assert_eq!(tree.node.worth, Standing::Value(Some(0.42)));
}

#[test]
fn grouping_twice_by_a_key_is_grouping_once() {
    let house = household();
    for key in [By::Attachment(house.sections.clone()), By::Urgency] {
        assert_eq!(
            house.tree(&by(&[key.clone(), key.clone(), By::Ancestry])),
            house.tree(&by(&[key.clone(), By::Ancestry])),
            "{key:?}"
        );
        assert_eq!(
            house.tree(&by(&[key.clone(), key.clone()])),
            house.tree(&by(&[key]))
        );
    }
}

#[test]
fn a_nodes_value_is_the_fulfillment_of_its_linked_term() {
    let house = household();
    let home = fpl::Prodrome::Legacy;
    let stores = fpl::Stores::new().with(
        home.clone(),
        fpl::Member {
            specs: prodrome_reading::fold::link_specs(&house.functions, house.functions.keys()),
            env: house.env.clone(),
        },
    );
    let now = fpl::instant_of(at(20));
    for classifier in [
        by(&[By::Attachment(house.sections.clone()), By::Ancestry]),
        by(&[By::Urgency, By::Ancestry]),
        by(&[By::Ancestry]),
        by(&[]),
    ] {
        let tree = house.tree(&classifier);
        for row in tree.nodes() {
            let fpl::Standing::Term(value) =
                fpl::link_term(&row.term, &home, &stores).fulfillment(now, &house.env)
            else {
                panic!("the household links: {:?}", row.place)
            };
            assert_eq!(row.worth, Standing::Value(value), "{:?}", row.place);
        }
        for entry in &house.entries {
            let is_root = matches!(&tree.node.place, Place::Root(root) if *root == entry.key);
            if house.members.contains_key(&entry.key) && !is_root {
                assert_eq!(
                    &todo_node(&tree, entry.key.as_str()).worth,
                    entry.price.standing()
                );
            }
        }
    }
}

#[test]
fn a_subtodo_sits_under_its_parent_and_the_root_holds_the_sections() {
    let house = household();
    let tree = house.tree(&by(&[By::Attachment(house.sections.clone()), By::Ancestry]));
    assert_eq!(tree.node.place, Place::Root(id("plan")));
    let sections: Vec<&Place> = tree.children.iter().map(|c| &c.node.place).collect();
    assert_eq!(sections.len(), 3, "work, home, not attached: {sections:?}");
    let work = tree
        .children
        .iter()
        .find(|c| c.node.place == Place::At(Segment::Todo(id("work"))))
        .expect("work");
    let [permit] = work.children.as_slice() else {
        panic!("permit alone at work's top: {:?}", work.children)
    };
    let [forms] = permit.children.as_slice() else {
        panic!("photos is done, so forms alone under permit")
    };
    assert_eq!(forms.children.len(), 1, "scan under forms, not under home");
    let home = tree
        .children
        .iter()
        .find(|c| c.node.place == Place::At(Segment::Todo(id("home"))))
        .expect("home");
    assert_eq!(home.children.len(), 1, "plants only; scan sits under forms");
}

#[test]
fn an_unknown_reference_carries_the_nodes_it_meets() {
    let house = folded(&[
        todo("parent", with(0.5, &["ghost"])),
        todo("fine", flat(0.9)),
    ]);
    let tree = house.tree(&by(&[By::Attachment(house.sections.clone()), By::Ancestry]));
    let unknown = Standing::Unknown(fpl::Unknown::node(fpl::Node::new(
        fpl::Prodrome::Legacy,
        "ghost",
    )));
    assert_eq!(todo_node(&tree, "parent").worth, unknown);
    assert_eq!(tree.children[0].node.worth, unknown, "the section");
    assert_eq!(tree.node.worth, unknown, "the root");
    assert_eq!(todo_node(&tree, "fine").worth, Standing::Value(Some(0.9)));
}

#[test]
fn a_todo_on_a_loop_carries_its_path_and_a_group_reads_it_as_absent() {
    let house = folded(&[
        todo("hen", with(0.5, &["egg"])),
        todo("egg", with(0.5, &["hen"])),
    ]);
    let tree = house.tree(&by(&[By::Ancestry]));
    for row in tree.nodes() {
        match &row.place {
            Place::At(Segment::Todo(_)) => {
                assert!(matches!(row.worth, Standing::OnLoop(_)), "{row:?}");
            }
            Place::All | Place::Sections | Place::Root(_) | Place::At(_) => {
                assert_eq!(row.worth, Standing::Value(None), "{row:?}");
            }
        }
    }
    assert_eq!(tree.children.len(), 2, "each under the other, both placed");
}

/// Under every grouping, the children of every node ascend in value: low is urgent, so the
/// most urgent line comes first at each level.
#[test]
fn children_ascend_in_value_at_every_level() {
    fn ascends(tree: &Tree<Row>) {
        let values: Vec<f64> = tree
            .children
            .iter()
            .map(|c| match c.node.worth {
                Standing::Value(Some(value)) => value,
                Standing::Value(None) | Standing::OnLoop(_) | Standing::Unknown(_) => {
                    panic!("{:?} has no value", c.node.place)
                }
            })
            .collect();
        assert!(values.is_sorted_by(|a, b| a <= b), "{values:?}");
        tree.children.iter().for_each(ascends);
    }
    let house = household();
    for generators in [&[][..], &[By::Ancestry], &[By::Urgency, By::Ancestry]] {
        ascends(&house.tree(&by(generators)));
    }
    // The sections stand in the order of the root's edges, so only what is below them ascends.
    let sectioned = house.tree(&by(&[By::Attachment(house.sections.clone()), By::Ancestry]));
    sectioned.children.iter().for_each(ascends);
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
            let house = folded_at(&[todo_at("far", term.clone(), *end)], *end);
            let tree = house.tree(&by(&[By::Ancestry]));
            assert_eq!(
                todo_node(&tree, "far").worth,
                Standing::Value(Some(0.5)),
                "{term:?} at {end:?}"
            );
        }
    }
}

fn id(name: &str) -> TodoId {
    TodoId::new(name).expect("an id")
}

fn group(members: &[&str]) -> Term {
    let edges = members.iter().map(|m| Edge::to(id(m))).collect();
    Group::new(PRIORITY_POWER, edges)
        .expect("a group")
        .term()
        .clone()
}

/// The root's members are the top, in the order of its edges; a todo that two groups name stands
/// under both; a todo that no group reaches stands last, under `Unattached`; the root is no row.
#[test]
fn the_sections_are_the_roots_groups_and_what_no_group_reaches_comes_last() {
    let store = folded(&[
        todo("plan", group(&["zeta", "alpha"])),
        todo("zeta", group(&["both", "inner"])),
        todo("inner", group(&["deep"])),
        todo("alpha", group(&["both"])),
        todo("both", flat(0.5)),
        todo("deep", flat(0.6)),
        todo("loose", flat(0.1)),
    ]);
    let tree = store
        .tree(&Classifier::by(By::Attachment(store.sections.clone())).combine(by(&[By::Ancestry])));
    assert_eq!(tree.node.place, Place::Root(id("plan")));
    let top: Vec<&Place> = tree.children.iter().map(|c| &c.node.place).collect();
    assert_eq!(
        top,
        [
            &Place::At(Segment::Todo(id("zeta"))),
            &Place::At(Segment::Todo(id("alpha"))),
            &Place::At(Segment::Unattached),
        ]
    );
    let under = |section: &Tree<Row>| -> Vec<String> {
        section
            .nodes()
            .iter()
            .filter_map(|row| match &row.place {
                Place::At(Segment::Todo(todo)) => Some(todo.as_str().to_owned()),
                Place::All | Place::Sections | Place::Root(_) | Place::At(_) => None,
            })
            .collect()
    };
    assert_eq!(under(&tree.children[0]), ["zeta", "both", "inner", "deep"]);
    assert_eq!(under(&tree.children[1]), ["alpha", "both"]);
    assert_eq!(under(&tree.children[2]), ["loose"]);
}

/// A store with no root and two groups has two sections, and its other todos are not attached.
#[test]
fn a_store_with_two_groups_and_no_root_has_two_sections_and_the_rest_is_not_attached() {
    let store = folded(&[
        todo("work", group(&["permit"])),
        todo("home", group(&["plants"])),
        todo("permit", flat(0.4)),
        todo("plants", flat(0.9)),
        todo("taxes", flat(0.55)),
    ]);
    assert_eq!(
        store.sections,
        Sections::Several(vec![id("home"), id("work")])
    );
    let tree = store.tree(&by(&[By::Attachment(store.sections.clone()), By::Ancestry]));
    let top: Vec<&Place> = tree.children.iter().map(|c| &c.node.place).collect();
    assert_eq!(
        top,
        [
            &Place::At(Segment::Todo(id("home"))),
            &Place::At(Segment::Todo(id("work"))),
            &Place::At(Segment::Unattached),
        ]
    );
    assert_eq!(
        tree.children[2].children[0].node.place,
        Place::At(Segment::Todo(id("taxes")))
    );
}

fn situation(id: &str, level: f64) -> TodoEvent {
    of_kind("situation", id, flat(level), at(1))
}

/// `todo` moves each of `situations` to 0.9.
fn moves(todo: &str, situations: &[&str]) -> TodoEvent {
    let gain = Move {
        bound: Bound::AtLeast {
            level: Level::new(0.9).expect("a level"),
        },
        likelihood: Likelihood::CERTAIN,
    };
    let effects = Effects::Open {
        moves: situations.iter().map(|s| (id(s), gain)).collect(),
    };
    mk_effects_revised::<Record>(todo, at(2), "ada", effects, "moves").expect("effects")
}

/// Every route from the top of `tree` down to a node for `wanted`, each step `t:` for a todo,
/// `s:` for a situation, or `unattached`.
fn routes_to(tree: &Tree<Row>, wanted: &str) -> Vec<Vec<String>> {
    fn walk(node: &Tree<Row>, wanted: &str, above: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
        let step = match &node.node.place {
            Place::At(Segment::Todo(todo)) => Some((format!("t:{todo}"), todo.as_str())),
            Place::At(Segment::Situation(todo)) => Some((format!("s:{todo}"), todo.as_str())),
            Place::At(Segment::Unattached) => Some(("unattached".to_owned(), "")),
            Place::All | Place::Sections | Place::Root(_) | Place::At(Segment::Band(_)) => None,
        };
        let named = step.as_ref().map(|(_, todo)| *todo);
        above.extend(step.as_ref().map(|(step, _)| step.clone()));
        if named == Some(wanted) {
            out.push(above.clone());
        }
        for child in &node.children {
            walk(child, wanted, above, out);
        }
        if step.is_some() {
            above.pop();
        }
    }
    let mut out = Vec::new();
    walk(tree, wanted, &mut Vec::new(), &mut out);
    out.sort();
    out
}

/// A root over `system` (the backlog and the gate) and `paperwork` (the gate and the filing): the
/// gate is shared. `fix` moves the backlog and the gate, and `idle` moves nothing.
#[test]
fn a_todo_stands_under_each_situation_it_moves_and_one_that_moves_none_stands_last() {
    let store = folded(&[
        situation("backlog", 0.5),
        situation("gate", 0.8),
        situation("filing", 0.6),
        todo("system", group(&["backlog", "gate"])),
        todo("paperwork", group(&["gate", "filing"])),
        todo("plan", group(&["system", "paperwork"])),
        todo("fix", fpl::mk_absent()),
        todo("idle", fpl::mk_absent()),
        moves("fix", &["backlog", "gate"]),
    ]);
    let tree = store.tree(&by(&[By::Attachment(store.sections.clone()), By::Ancestry]));
    let routes = |name: &str| routes_to(&tree, name);
    assert_eq!(
        routes("gate"),
        [["t:paperwork", "s:gate"], ["t:system", "s:gate"]]
    );
    assert_eq!(
        routes("fix"),
        [
            ["t:paperwork", "s:gate", "t:fix"],
            ["t:system", "s:backlog", "t:fix"],
            ["t:system", "s:gate", "t:fix"],
        ]
    );
    assert_eq!(routes("idle"), [["unattached", "t:idle"]]);
}

/// Prodrome law 236: a write of moves leaves a store with no effects in force without any.
#[test]
fn a_write_of_moves_leaves_a_store_with_no_effects_in_force_without_any() {
    use suzatary_base::zone::{Moment, Zone};
    use suzatary_record::moves::{Given, MoveEdit, Moving};
    use suzatary_record::todo::Patch;

    let mut events = vec![
        situation("gate", 0.8),
        todo("system", group(&["gate"])),
        todo("fix", fpl::mk_absent()),
    ];
    let gain = Move {
        bound: Bound::AtLeast {
            level: Level::new(0.9).expect("a level"),
        },
        likelihood: Likelihood::CERTAIN,
    };
    let moving = Moving {
        todo: "fix".to_owned(),
        edits: vec![MoveEdit::Set(id("gate"), Given::Done(gain))],
        due: Patch::Set(suzatary_record::moves::Due::Day(
            chrono::NaiveDate::from_ymd_opt(2030, 1, 1).expect("a day"),
        )),
        why: String::new(),
    };
    let preview = Preview::chain(&events);
    let (first, rest) = suzatary_todo::authoring::revise_effects(
        preview.sides(),
        &moving,
        Moment {
            at: at(10),
            zone: Zone::UTC,
        },
        "ada",
        &Untrusted::none(),
    )
    .expect("the moves are written");
    events.push(first);
    events.extend(rest);
    let after = folded_at(&events, at(20));
    assert!(prodrome_reading::link::movers(&after.entries).is_empty());
}

/// A move set in a store with no effects in force is undone by a drop: the todo leaves the goal's group.
#[test]
fn a_dropped_move_in_a_store_with_no_effects_in_force_takes_the_todo_out_of_the_goals_group() {
    use suzatary_base::zone::{Moment, Zone};
    use suzatary_record::moves::{Given, MoveEdit, Moving};
    use suzatary_record::todo::Patch;

    let mut events = vec![situation("gate", 0.8), todo("fix", fpl::mk_absent())];
    let gain = Move {
        bound: Bound::AtLeast {
            level: Level::new(0.9).expect("a level"),
        },
        likelihood: Likelihood::CERTAIN,
    };
    let revising = |edits, events: &mut Vec<_>, instant| {
        let preview = Preview::chain(events);
        let moving = Moving {
            todo: "fix".to_owned(),
            edits,
            due: Patch::Keep,
            why: String::new(),
        };
        let (first, rest) = suzatary_todo::authoring::revise_effects(
            preview.sides(),
            &moving,
            Moment {
                at: at(instant),
                zone: Zone::UTC,
            },
            "ada",
            &Untrusted::none(),
        )
        .expect("the moves are written");
        events.push(first);
        events.extend(rest);
    };
    revising(
        vec![MoveEdit::Set(id("gate"), Given::Done(gain))],
        &mut events,
        10,
    );
    let held = |events: &[_]| {
        let after = folded_at(events, at(30));
        let gate = after
            .entries
            .iter()
            .find(|entry| entry.key == id("gate"))
            .expect("the goal");
        prodrome_todo::group::Group::of_term(prodrome_reading::groups::in_force(
            gate.spec(),
            prodrome_data::instant::instant_of(at(30)),
        ))
        .map_or(0, |group| group.edges().len())
    };
    assert_eq!(held(&events), 1);
    revising(vec![MoveEdit::Drop(id("gate"))], &mut events, 20);
    assert_eq!(held(&events), 0);
}
