//! The law of an edit: it writes the register it edits. An edit that states no number leaves the
//! spec register as it was, its candidates and the writes they come from, over histories that hold
//! revisions of the spec, writes of an untrusted actor and writes made apart.

use proptest::prelude::*;

use prodrome_data::event::{Actor, TodoId};
use prodrome_data::instant::instant_of;
use prodrome_data::level::Level;
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::{self, Stores};
use prodrome_reading::work::Link;
use prodrome_reading::{fold, view};
use prodrome_term::term::Term;
use prodrome_todo::event::{Left, mk_cancelled, mk_completed, mk_reopened, mk_spec_revised};
use prodrome_todo::group::{Edge, Group};
use suzatary_base::capability::Parses;
use suzatary_base::refusal::Refusal;
use suzatary_base::zone::{Moment, Zone};
use suzatary_record::moves::{MoveEdit, Moving};
use suzatary_record::record::{MarkupSource, TodoEvent, mk_authored};
use suzatary_record::todo::{Patch, TodoFields, TodoPatch};
use suzatary_signatures::believed::{Believed, Preview};
use suzatary_signatures::chain_set::Levels;
use suzatary_todo::authoring::{NewTodo, build_subtodo, confirm_todo, update_todo};
use suzatary_todo::held::Held;
use suzatary_todo::one_store::in_force;
use suzatary_todo::undo::undo;
use suzatary_todo::waits::Waits;
use suzatary_todo::work::revise_moves;

const TODO: &str = "filething";

#[derive(Debug, Clone, Copy)]
enum Writer {
    Ada,
    Triage,
}

impl Writer {
    fn name(self) -> &'static str {
        match self {
            Self::Ada => "ada",
            Self::Triage => "triage",
        }
    }
}

#[derive(Debug, Clone)]
enum Act {
    Author(Option<f64>),
    Respec(f64),
    Complete,
    Cancel,
    Reopen,
}

/// What a write rests on: every write before it, or all but the last.
#[derive(Debug, Clone, Copy)]
enum Rests {
    OnAll,
    Apart,
}

#[derive(Debug, Clone, Copy)]
enum Edit {
    Body,
    Detail,
    DetailAppend,
    Rationale,
    Waiting,
    Unblock,
    Checklist,
}

impl Edit {
    fn patch(self) -> TodoPatch {
        let text = Patch::Set("A text.".to_owned());
        let mut patch = TodoPatch::default();
        match self {
            Self::Body => patch.body = text,
            Self::Detail => patch.detail = text,
            Self::DetailAppend => patch.detail_append = text,
            Self::Rationale => patch.rationale = text,
            Self::Waiting => patch.waiting_on = text,
            Self::Unblock => patch.clear_waiting_on = true,
            Self::Checklist => patch.subtodos = Patch::Set(vec![]),
        }
        patch
    }
}

fn untrusted() -> Untrusted {
    Untrusted::of([Actor::new("triage").expect("an actor")])
}

fn at(hour: usize) -> Datetime {
    let hour = u32::try_from(hour).expect("a short history");
    Datetime::new(2026, 9, 7, hour, 0, 0, 0).expect("an instant")
}

fn level(value: f64) -> Term {
    fpl::mk_flat(value).expect("a flat")
}

fn written(act: &Act, writer: Writer, hour: usize) -> TodoEvent {
    let actor = writer.name();
    match act {
        Act::Author(stated) => mk_authored(
            TODO,
            at(hour),
            actor,
            "todo",
            at(0),
            MarkupSource::escaped(&format!("Text {hour}")),
            stated.map_or_else(fpl::mk_absent, level),
            vec!["why".to_owned()],
            "",
            MarkupSource::empty(),
            None,
            vec![],
            vec![],
            "",
        ),
        Act::Respec(value) => mk_spec_revised(TODO, at(hour), actor, level(*value), ""),
        Act::Complete => mk_completed(TODO, at(hour), actor, ""),
        Act::Cancel => mk_cancelled(TODO, at(hour), actor, ""),
        Act::Reopen => mk_reopened(TODO, at(hour), actor, ""),
    }
    .expect("an event")
}

fn after(chain: &Preview, event: TodoEvent) -> Preview {
    let mut chain = chain.clone();
    chain.ahead(event).expect("a write");
    chain
}

/// The history the steps write after a first record with a level of 0.3.
fn history(steps: &[(Act, Writer, Rests)]) -> Preview {
    let first = written(&Act::Author(Some(0.3)), Writer::Ada, 0);
    let mut chain = after(&Preview::default(), first);
    let mut earlier = chain.clone();
    for (index, (act, writer, rests)) in steps.iter().enumerate() {
        let event = written(act, *writer, index + 1);
        let next = match rests {
            Rests::OnAll => after(&chain, event),
            Rests::Apart => {
                let mut objects = chain.objects().to_vec();
                for object in after(&earlier, event).objects() {
                    if !objects.contains(object) {
                        objects.push(object.clone());
                    }
                }
                Preview::of(objects).expect("a history")
            }
        };
        earlier = std::mem::replace(&mut chain, next);
    }
    chain
}

type Register = (Vec<Term>, Vec<Datetime>);

fn after_all(chain: &Preview, events: Vec<TodoEvent>) -> Preview {
    events
        .into_iter()
        .fold(chain.clone(), |chain, event| after(&chain, event))
}

/// The spec register: each candidate, and the instant of each write in force.
fn judged(chain: &Preview) -> Register {
    register(chain, &untrusted())
}

fn register(chain: &Preview, policy: &Untrusted) -> Register {
    let id = TodoId::new(TODO).expect("an id");
    let specs = Believed::of(chain.sides(), at(23), policy)
        .expect("folds")
        .specs
        .remove(&id);
    (specs.unwrap_or_default(), spec_writes(chain, &id, policy))
}

/// The instant of each write in force of the spec of `todo`, in order.
fn spec_writes(chain: &Preview, todo: &TodoId, policy: &Untrusted) -> Vec<Datetime> {
    let folded = prodrome_dag::registers::fold(&chain.sides().0);
    let mut writes: Vec<Datetime> = folded
        .prodromes()
        .values()
        .filter_map(|prodrome| prodrome.get(todo))
        .flat_map(|stream| {
            fold::read(stream, Some(instant_of(at(23))), policy)
                .spec_writes()
                .into_iter()
                .map(|stamp| stamp.event.header.at)
                .collect::<Vec<_>>()
        })
        .collect();
    writes.sort();
    writes
}

fn held(chain: &Preview) -> Held {
    Held::read(chain.sides(), TODO, at(23), &untrusted()).expect("the todo")
}

fn edited(chain: &Preview, patch: &TodoPatch, hour: usize) -> Result<TodoEvent, Refusal> {
    update_todo(
        &held(chain),
        patch,
        moment(hour),
        "ada",
        &Waits::empty("life"),
        "",
        &Parses,
    )
}

fn act() -> impl Strategy<Value = Act> {
    prop_oneof![
        proptest::option::of(0.0f64..1.0).prop_map(Act::Author),
        (0.0f64..1.0).prop_map(Act::Respec),
        Just(Act::Complete),
        Just(Act::Cancel),
        Just(Act::Reopen),
    ]
}

fn steps() -> impl Strategy<Value = Vec<(Act, Writer, Rests)>> {
    let writer = prop_oneof![Just(Writer::Ada), Just(Writer::Triage)];
    let rests = prop_oneof![Just(Rests::OnAll), Just(Rests::Apart)];
    proptest::collection::vec((act(), writer, rests), 0..8)
}

fn edit() -> impl Strategy<Value = Edit> {
    prop_oneof![
        Just(Edit::Body),
        Just(Edit::Detail),
        Just(Edit::DetailAppend),
        Just(Edit::Rationale),
        Just(Edit::Waiting),
        Just(Edit::Unblock),
        Just(Edit::Checklist),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// Each edit in turn, then the undo of the last, leaves the register as the history had it.
    #[test]
    fn an_edit_that_states_no_number_judges_nothing(
        steps in steps(),
        edits in proptest::collection::vec(edit(), 1..4),
    ) {
        let mut chain = history(&steps);
        let before = judged(&chain);
        for (index, edit) in edits.iter().enumerate() {
            let event = edited(&chain, &edit.patch(), 10 + index).expect("an edit of the words");
            chain = after(&chain, event);
            prop_assert_eq!(&judged(&chain), &before);
        }
        let undone = undo(chain.sides(), TODO, at(15), "ada", &untrusted()).expect("an undo");
        prop_assert_eq!(&judged(&after_all(&chain, undone)), &before);
    }

    /// Confirming keeps every number, a claimed one included, and judges only where an untrusted
    /// actor wrote the number that stands: then the confirmation is what holds it.
    #[test]
    fn confirming_keeps_the_number(steps in steps()) {
        let chain = history(&steps);
        let (specs, writes) = register(&chain, &Untrusted::default());
        let Ok(confirmed) = confirm_todo(chain.sides(), TODO, at(12), "ada", &untrusted(), "") else {
            return Ok(());
        };
        let theirs = chain.sides().0.iter().any(|node| {
            node.event().is_some_and(|event| {
                writes.contains(&event.header.at) && event.header.actor.as_str() == "triage"
            })
        });
        let next = after_all(&chain, confirmed);
        let (kept, held_by) = register(&next, &Untrusted::default());
        if theirs {
            prop_assert_eq!(&kept, &specs[..1]);
            prop_assert_eq!(&held_by, &vec![at(12)]);
            prop_assert_eq!(judged(&next), (kept, held_by));
        } else {
            prop_assert_eq!((kept, held_by), (specs, writes));
        }
    }
}

/// The report: a level set by itself, then a paragraph added.
#[test]
fn a_paragraph_keeps_a_level_set_after_the_record() {
    let chain = history(&[(Act::Respec(0.6), Writer::Ada, Rests::OnAll)]);
    let event = edited(&chain, &Edit::DetailAppend.patch(), 2).expect("an edit");
    let believed = Believed::of(after(&chain, event).sides(), at(23), &untrusted()).expect("folds");
    assert_eq!(
        believed.specs[&TodoId::new(TODO).expect("an id")],
        vec![level(0.6)]
    );
}

fn moment(hour: usize) -> Moment {
    Moment {
        at: at(hour),
        zone: Zone::UTC,
    }
}

fn stated(todo: &str, kind: &str, spec: Term) -> TodoEvent {
    let body = MarkupSource::escaped("A title");
    let why = vec!["why".to_owned()];
    let none = MarkupSource::empty();
    mk_authored(
        todo,
        at(0),
        "ada",
        kind,
        at(0),
        body,
        spec,
        why,
        "",
        none,
        None,
        vec![],
        vec![],
        "",
    )
    .expect("a record")
}

/// What an edit of a goal's words keeps: its level now, the instants it was stated at, what each
/// todo leaves of it, and each group that no group holds.
#[derive(Debug, PartialEq)]
struct Kept {
    level: Option<f64>,
    stated: Vec<Datetime>,
    links: Vec<(TodoId, Left)>,
    tops: Vec<TodoId>,
}

fn kept(chain: &Preview) -> Kept {
    let (nodes, bodies) = chain.sides();
    let read = view::read_with(nodes, bodies, at(23), &untrusted(), &Stores::new()).expect("reads");
    let levels = Levels::of(&read.entries, &read.set, instant_of(at(23))).expect("levels");
    let goal = TodoId::new(TODO).expect("an id");
    let row = read
        .entries
        .iter()
        .find(|entry| entry.key == goal)
        .expect("the goal");
    let groups: Vec<(TodoId, Group)> = read
        .entries
        .iter()
        .filter_map(|entry| Some((entry.key.clone(), Group::of_term(in_force(entry))?)))
        .collect();
    let within = |todo: &TodoId| {
        let edges = groups.iter().flat_map(|(_, group)| group.edges());
        edges.into_iter().any(|edge| edge.member.todo() == todo)
    };
    Kept {
        level: levels.value(row).expect("it links"),
        stated: spec_writes(chain, &goal, &untrusted()),
        links: read
            .entries
            .iter()
            .filter_map(|entry| Some((entry.key.clone(), *entry.reading.costs.get(&goal)?)))
            .collect(),
        tops: groups
            .iter()
            .map(|(todo, _)| todo.clone())
            .filter(|todo| !within(todo))
            .collect(),
    }
}

/// A goal set to 60% with two links, one of them done since, in a group: 80% now.
fn a_goal_with_links() -> Preview {
    let goal = TodoId::new(TODO).expect("an id");
    let top = Group::new(-4.0, vec![Edge::to(goal.clone())]).expect("a group");
    let mut chain = Preview::chain(&[
        stated(TODO, "situation", level(0.3)),
        stated("above", "situation", top.term().clone()),
        stated("first", "todo", level(0.7)),
        stated("second", "todo", level(0.7)),
    ]);
    chain = after(&chain, written(&Act::Respec(0.6), Writer::Ada, 1));
    for (todo, done) in [("first", 0.8), ("second", 0.7)] {
        let link = Link {
            goal: goal.clone(),
            now: None,
            done: Level::new(done).ok(),
            missed: None,
        };
        let moving = Moving {
            todo: todo.to_owned(),
            edits: vec![MoveEdit::Set(link)],
            due: Patch::Keep,
            why: String::new(),
        };
        let linked = revise_moves(chain.sides(), &moving, moment(2), "ada", &untrusted());
        chain = after_all(&chain, linked.expect("a link"));
    }
    after(
        &chain,
        mk_completed("first", at(3), "ada", "").expect("an event"),
    )
}

/// The level of a goal is what was last said of it and the links closed since: an edit of its words and a
/// subtodo beside it change none of that.
#[test]
fn a_goal_keeps_its_level_and_its_links() {
    let mut chain = a_goal_with_links();
    let before = kept(&chain);
    assert!(
        (before.level.expect("a level") - 0.8).abs() < 1e-9,
        "{before:?}"
    );
    assert_eq!(before.stated, vec![at(2)]);
    assert_eq!(before.links.len(), 2);
    assert_eq!(before.tops, vec![TodoId::new("above").expect("an id")]);

    for (index, edit) in [Edit::Body, Edit::Detail, Edit::Rationale]
        .into_iter()
        .enumerate()
    {
        let event = edited(&chain, &edit.patch(), 10 + index).expect("an edit of the words");
        chain = after(&chain, event);
        assert_eq!(kept(&chain), before, "{edit:?}");
    }

    let above = Held::read(chain.sides(), "above", at(23), &untrusted()).expect("the group");
    let new = NewTodo {
        todo: "beside".to_owned(),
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
    let waits = Waits::empty("life");
    let (child, grown) = build_subtodo(
        &new,
        &above,
        &Stores::new(),
        moment(13),
        "ada",
        &waits,
        &Parses,
    )
    .expect("a subtodo");
    chain = after(&after(&chain, child), grown);
    assert_eq!(kept(&chain), before);
}
