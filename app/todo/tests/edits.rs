//! The law of an edit: it writes the register it edits. An edit that states no number leaves the
//! spec register as it was, its candidates and the writes they come from, over histories that hold
//! revisions of the spec, writes of an untrusted actor and writes made apart.

use proptest::prelude::*;

use prodrome_dag::policy::Policy;
use prodrome_data::event::{Actor, Hash, TodoId};
use prodrome_data::instant::instant_of;
use prodrome_data::literal::Datetime;
use prodrome_data::policy::{Everything, Untrusted};
use prodrome_fpl::fpl;
use prodrome_reading::fold;
use prodrome_term::term::Term;
use prodrome_todo::event::{mk_cancelled, mk_completed, mk_reopened, mk_spec_revised};
use suzatary_base::capability::Parses;
use suzatary_base::refusal::Refusal;
use suzatary_base::zone::{Moment, Zone};
use suzatary_record::record::{MarkupSource, TodoEvent, mk_authored};
use suzatary_record::todo::{Patch, TodoPatch};
use suzatary_signatures::believed::{Believed, Preview};
use suzatary_todo::authoring::{confirm_todo, undo, update_todo};
use suzatary_todo::held::Held;
use suzatary_todo::waits::Waits;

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

type Register = (Vec<Term>, Vec<(Hash, Datetime)>);

/// The spec register: each candidate, and the name and instant of the write it comes from.
fn judged(chain: &Preview) -> Register {
    register(chain, &untrusted())
}

fn register(chain: &Preview, policy: &impl Policy<TodoEvent>) -> Register {
    let id = TodoId::new(TODO).expect("an id");
    let folded = prodrome_dag::registers::fold(&chain.sides().0);
    let mut specs = Vec::new();
    let mut writes = Vec::new();
    for prodrome in folded.prodromes().values() {
        if let Some(stream) = prodrome.get(&id) {
            let registers = fold::read(stream, Some(instant_of(at(23))), policy);
            specs.extend(registers.specs().into_iter().cloned());
            let stamps = registers.spec_writes();
            writes.extend(stamps.iter().map(|stamp| (stamp.name, stamp.event.at())));
        }
    }
    (specs, writes)
}

fn held(chain: &Preview) -> Held {
    Held::read(chain.sides(), TODO, at(23), &untrusted()).expect("the todo")
}

fn edited(chain: &Preview, patch: &TodoPatch, hour: usize) -> Result<TodoEvent, Refusal> {
    let now = Moment {
        at: at(hour),
        zone: Zone::UTC,
    };
    update_todo(
        &held(chain),
        patch,
        now,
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
        let mut stream = vec![(Hash::of_bytes(&[0]), TodoEvent::Authored(Box::new(held(&chain).record().clone())))];
        for (index, edit) in edits.iter().enumerate() {
            let event = edited(&chain, &edit.patch(), 10 + index).expect("an edit of the words");
            chain = after(&chain, event.clone());
            stream.push((Hash::of_bytes(&[1]), event));
            prop_assert_eq!(&judged(&chain), &before);
        }
        let undone = undo(&stream, TODO, at(15), "ada", &untrusted()).expect("an undo");
        prop_assert_eq!(&judged(&after(&chain, undone)), &before);
    }

    /// Confirming keeps every number, a claimed one included, and judges only where an untrusted
    /// actor wrote the number that stands: then the confirmation is what holds it.
    #[test]
    fn confirming_keeps_the_number(steps in steps()) {
        let chain = history(&steps);
        let (specs, writes) = register(&chain, &Everything);
        let Ok(confirmed) = confirm_todo(chain.sides(), TODO, at(12), "ada", &untrusted(), "") else {
            return Ok(());
        };
        let theirs = chain.sides().0.iter().any(|node| {
            writes.iter().any(|(name, _)| name == node.name())
                && node.event().is_some_and(|event| event.actor().as_str() == "triage")
        });
        let next = after(&chain, confirmed);
        let (kept, held_by) = register(&next, &Everything);
        if theirs {
            prop_assert_eq!(&kept, &specs[..1]);
            prop_assert_eq!(held_by.iter().map(|(_, at)| *at).collect::<Vec<_>>(), vec![at(12)]);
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
