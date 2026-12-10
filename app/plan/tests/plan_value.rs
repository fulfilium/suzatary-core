//! The translation of a stored priority and deadline into the leaf of the todo's own state under
//! an offset, written out as the store holds them.

use std::collections::BTreeMap;

use prodrome_data::change::mk_change;
use prodrome_data::event::{Hash, seal_hash};
use prodrome_data::genesis::mk_genesis;
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::{Delta, instant_of};
use prodrome_term::fpl;
use prodrome_term::term::Term;
use suzatary_base::chains::ChainName;
use suzatary_plan::plan_value::translations;
use suzatary_record::decoration::records_of;
use suzatary_record::record::{Envelope, MarkupSource, TodoEvent, mk_authored, stored};
use suzatary_signatures::believed::Preview;
use suzatary_signatures::chain_set::Read;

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

fn store(todos: Vec<TodoEvent>) -> Vec<(Hash, Envelope)> {
    let begun = Envelope::Genesis(mk_genesis("todos", &format!("{:032x}", 7)).expect("a genesis"));
    let home = seal_hash(&begun);
    let mut objects = vec![(home, begun)];
    for event in todos {
        let change = Envelope::Change(mk_change(home, vec![], stored(event)).expect("a change"));
        objects.push((seal_hash(&change), change));
    }
    objects
}

/// Each todo's term as the store prints it, after `revisions` are written to `objects`.
fn terms(objects: Vec<(Hash, Envelope)>, revisions: Vec<TodoEvent>) -> BTreeMap<String, String> {
    let mut preview = Preview::of(objects).expect("a history");
    for revision in revisions {
        preview.ahead(revision).expect("written ahead");
    }
    let chain = ChainName::new("todos").expect("a slug");
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), preview.objects().to_vec())]);
    let set = read.set(at(3));
    let held = set.held(&chain).expect("it is held");
    let entries = set.entries(&chain).expect("it reads");
    let records = records_of(&held.sides.0);
    suzatary_todo::shown::open(&entries, &records)
        .into_iter()
        .map(|(entry, record)| {
            (
                entry.key.as_str().to_owned(),
                fpl::print_term(&record.payload.spec),
            )
        })
        .collect()
}

#[test]
fn a_priority_and_a_deadline_move_under_their_offsets_and_a_cycle_stays() {
    let deadline =
        fpl::mk_decay(0.75, 0.5, instant_of(at(20)), Delta::days(10), None).expect("a decay");
    let cycle = fpl::mk_periodic(
        Delta::days(7),
        instant_of(at(1)),
        fpl::mk_flat(0.6).expect("a flat"),
    )
    .expect("a periodic");
    let objects = store(vec![
        record("priority", fpl::mk_flat(0.4).expect("a flat")),
        record("deadline", deadline),
        record("cycle", cycle),
    ]);
    let chain = ChainName::new("todos").expect("a slug");
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), objects.clone())]);
    let set = read.set(at(3));
    let held = set.held(&chain).expect("it is held");
    let entries = set.entries(&chain).expect("it reads");
    let records = records_of(&held.sides.0);
    let revisions = translations(&entries, &records, at(3), "ada").expect("revisions");
    assert_eq!(revisions.len(), 2, "the cycle is not translated");
    let before = terms(objects.clone(), Vec::new());
    let after = terms(objects, revisions);
    let due =
        "end_date=datetime(2026, 9, 20, 12, 0, 0), lead_up=timedelta(days=10), start_date=None";
    assert_eq!(before["priority"], "Flat(value=0.4)");
    assert_eq!(after["priority"], "Offset(delta=0.4, term=Flat(value=0.0))");
    assert_eq!(
        before["deadline"],
        format!("Decay(start=0.75, end=0.5, {due})")
    );
    assert_eq!(
        after["deadline"],
        format!("Offset(delta=0.5, term=Decay(start=0.5, end=0.0, {due}))")
    );
    assert_eq!(after["cycle"], before["cycle"]);
}
