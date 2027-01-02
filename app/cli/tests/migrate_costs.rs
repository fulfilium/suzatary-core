//! `suzatary todos migrate-costs` over stores that hold effects in the old form, written as the
//! release before this one wrote them: each goal keeps its level, each signature of a key that the
//! box holds is made again, and a second run does nothing. The file leaves with the verb.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use prodrome_dag::sign::Secret;
use prodrome_data::event::{Envelope, Hash, TodoId, canonical_envelope, parse_event, seal_hash};
use prodrome_data::instant::instant_of;
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_data::schema::both::{Both, Union};
use prodrome_data::schema::side::Side;
use prodrome_fpl::fpl::Stores;
use prodrome_reading::course::{Course, courses};
use prodrome_reading::migrate::{Then, ThenVocabulary};
use prodrome_reading::sides::Sided;
use prodrome_reading::view::read_with;
use prodrome_store::store::{EventStore, Sender};
use prodrome_term::definitions::{Definitions, DefinitionsVocabulary};
use prodrome_term::fpl;
use suzatary_base::zone::{Moment, Zone};
use suzatary_record::moves::shown_of;
use suzatary_record::record::{ChainEvent, GENESIS, Record, TodoEvent, open, stored};
use suzatary_signatures::signatures::{AGENT_KEY, BOX_KEY};
use suzatary_store::store::append_to;

use super::todos::{a_chain, a_plain, a_signing_instance, objects, scratch, signing};

const OWN: &str = "9999999999999999999999999999999999999999999999999999999999999999";
const AGENT: &str = "8888888888888888888888888888888888888888888888888888888888888888";
const PHONE: &str = "1111111111111111111111111111111111111111111111111111111111111111";

/// `mend` closes half of what `calm` lacks if it is done by June 10, and `calm` falls to 10% if it
/// is not.
const MEND: &str = "EffectsRevised(todo='mend', at=datetime(2026, 9, 2, 9, 0, 0), actor='ada', \
                    effects=Due(deadline=datetime(2098, 6, 10, 17, 0, 0), moves=(('calm', \
                    Outcome(done=Move(bound=Closes(share=0.5), likelihood=1.0), missed=0.1)),)), \
                    note='')";
const SWEEP: &str = "EffectsRevised(todo='sweep', at=datetime(2026, 9, 2, 9, 0, 0), actor='ada', \
                     effects=Open(moves=(('calm', Move(bound=Closes(share=0.5), \
                     likelihood=1.0)),)), note='')";
const SWEPT: &str =
    "Completed(todo='sweep', at=datetime(2026, 9, 3, 9, 0, 0), actor='ada', note='')";

type OldStore = EventStore<Both<Then<Record>, Definitions>, Untrusted>;

fn secret(seed: &str) -> Secret {
    Secret::new(seed).expect("a seed")
}

fn run(instance: &Path, args: &[&str]) -> (bool, String) {
    let seeds = [
        (BOX_KEY, OWN.to_owned()),
        (AGENT_KEY, AGENT.to_owned()),
        (suzatary_mail::mail::dedup_key::DEDUP_KEY, "7".repeat(64)),
    ];
    let output = signing(instance, args, &seeds);
    let said = [output.stdout, output.stderr]
        .map(|bytes| String::from_utf8(bytes).expect("text"))
        .concat();
    (output.status.success(), said)
}

fn ran(instance: &Path, args: &[&str]) -> String {
    let (ok, said) = run(instance, args);
    assert!(ok, "{args:?}: {said}");
    said
}

fn store_in_the_old_form(events: &Path) -> OldStore {
    let vocabulary =
        Union::new(ThenVocabulary::default(), DefinitionsVocabulary::default()).expect("no clash");
    EventStore::at(events, Untrusted::none(), vocabulary)
}

/// Write `event` in the old form, signed by `key` where there is one.
fn written(events: &Path, event: &str, key: Option<&Secret>) -> Hash {
    let store = store_in_the_old_form(events);
    let event: Then<Record> =
        parse_event(&ThenVocabulary::default(), event).expect("an event of the old form");
    let name = store
        .append(Both::of(Side::Left(event)))
        .expect("the event is written");
    if let Some(key) = key {
        let signed = Envelope::<Both<Then<Record>, Definitions>>::Signed(key.sign(&name));
        let named = seal_hash(&signed);
        let print = BTreeMap::from([(named, canonical_envelope(&signed))]);
        store
            .adopt_objects(&print, &named, Sender::Keeper)
            .expect("the signature is written");
    }
    name
}

/// The store `events` of the box, with the goal `calm` at 30% and the open todos `mend` and
/// `sweep`, which do nothing for it yet.
fn plain(root: &Path, events: &str) {
    let store = open(root.join(events), Untrusted::none());
    for (id, kind, spec) in [
        ("calm", "situation", fpl::mk_flat(0.3).expect("a term")),
        ("mend", "todo", fpl::mk_absent()),
        ("sweep", "todo", fpl::mk_absent()),
    ] {
        append_to(&store, GENESIS, stored(a_plain(id, kind, spec))).expect("appends");
    }
}

fn a_box(name: &str) -> (PathBuf, PathBuf) {
    let root = scratch(name);
    a_chain(&root);
    plain(&root, "events");
    let instance = a_signing_instance(&root, &secret(OWN).public());
    (root, instance)
}

/// What the app reads of `calm` and `mend` in the moved store: the level of `calm`, its level with
/// `mend` done and once `mend` is late, in percent, and the deadline of `mend`.
fn assert_moved(root: &Path) {
    // The move writes at the clock of the box, so the reading is of a later day.
    let now = Datetime::new(2097, 1, 1, 9, 0, 0, 0).expect("an instant");
    let dag = open(root.join("events"), Untrusted::none())
        .dag()
        .expect("the store reads");
    let sides = ChainEvent::sides(dag.nodes().expect("nodes"));
    let read = read_with(&sides.0, &sides.1, now, &Untrusted::none(), &Stores::new())
        .expect("the store reads in the new form");
    let mend = TodoId::new("mend").expect("an id");
    let moment = Moment {
        at: now,
        zone: Zone::UTC,
    };
    let works = shown_of(&read.entries, &mend, moment, &read.set).expect("levels");
    let goals: Vec<_> = works.iter().flat_map(|work| &work.goals).collect();
    let [calm] = goals[..] else {
        panic!("mend holds down one goal, not {goals:?}");
    };
    let percent = |level: Option<f64>| level.map(|level| (level * 1000.0).round() / 10.0);
    assert_eq!(calm.goal, "calm");
    assert_eq!(
        [calm.now, calm.done, calm.missed].map(percent),
        [Some(65.0), Some(82.5), Some(10.0)],
        "half of what 30% lacks, half of the rest, and what was said of the deadline"
    );
    let entry = read.entries.iter().find(|entry| entry.key == mend);
    let [Course::Due(due)] = &courses(entry.expect("mend"), &read.set)[..] else {
        panic!("mend has one deadline");
    };
    let said = Datetime::new(2098, 6, 10, 17, 0, 0, 0).expect("an instant");
    assert_eq!(due.end, instant_of(said));
}

fn named(root: &Path) -> Vec<Hash> {
    objects(root).iter().map(seal_hash).collect()
}

/// How many of the events that `key` signed are in the store.
fn signed_by(root: &Path, key: &Secret) -> usize {
    let held = objects(root);
    let names: Vec<Hash> = held.iter().map(seal_hash).collect();
    held.iter()
        .filter(|object| {
            matches!(object, Envelope::Signed(signed)
                if signed.key == key.public() && names.contains(&signed.object))
        })
        .count()
}

/// A dry run writes nothing. The move keeps the levels and the deadline, signs again what the box
/// signed, and counts what a phone signed, which the box signs when it is told to.
#[test]
fn a_private_store_moves_once_and_each_level_and_held_signature_stays() {
    let (root, instance) = a_box("migrate-costs-private");
    let (own, phone) = (secret(OWN), secret(PHONE));
    ran(&instance, &["device", "init"]);
    let trust = ["device", "trust", phone.public().as_str(), "--actor", "ada"].map(str::to_owned);
    ran(&instance, &trust.each_ref().map(String::as_str));
    let events = root.join("events");
    written(&events, MEND, Some(&own));
    written(&events, SWEEP, Some(&own));
    let swept = written(&events, SWEPT, Some(&phone));

    let size = || {
        std::fs::read_dir(events.join("objects"))
            .expect("objects")
            .count()
    };
    let before = size();
    let said = ran(&instance, &["todos", "migrate-costs", "--dry-run"]);
    assert!(said.contains("nothing was written"), "{said}");
    assert!(said.contains("remove 2 of the old form"), "{said}");
    assert_eq!(size(), before);

    let said = ran(&instance, &["todos", "migrate-costs"]);
    assert!(
        said.contains("life: 1 writes lose the signature of a device"),
        "{said}"
    );
    assert_moved(&root);
    assert!(
        !named(&root).contains(&swept),
        "what follows a removed event has a new name"
    );
    assert_eq!(signed_by(&root, &phone), 0);

    ran(&instance, &["device", "sign-unsigned", "--yes"]);
    ran(&instance, &["verify"]);
    assert!(signed_by(&root, &own) > 0);
    assert_moved(&root);

    let moved = named(&root);
    let said = ran(&instance, &["todos", "migrate-costs"]);
    assert!(said.contains("life: nothing to move"), "{said}");
    assert_eq!(named(&root), moved);
}

/// A public store holds no signature before the move or after it.
#[test]
fn a_public_store_moves_and_holds_no_signature() {
    let (root, instance) = a_box("migrate-costs-public");
    let events = root.join("events");
    std::fs::write(events.join("charter.toml"), "public = true\n").expect("a charter");
    for event in [MEND, SWEEP, SWEPT] {
        written(&events, event, None);
    }
    ran(&instance, &["todos", "migrate-costs"]);
    assert_moved(&root);
    let signed = |object: &Envelope<ChainEvent>| matches!(object, Envelope::Signed(_));
    assert!(!objects(&root).iter().any(signed));
}

/// A chain that holds both forms cannot move, and then no chain of the box does.
#[test]
fn one_chain_that_cannot_move_leaves_every_chain_as_it_was() {
    let (root, instance) = a_box("migrate-costs-refused");
    plain(&root, "events-work");
    let text = std::fs::read_to_string(&instance).expect("the instance");
    let work = "\n[[chains]]\nname = \"work\"\nevents = \"events-work\"\nuntrusted = []\n\
                actors = [\"ada\"]\nowner = \"ada\"\n";
    std::fs::write(&instance, text + work).expect("the instance");
    written(&root.join("events"), MEND, None);
    written(&root.join("events-work"), MEND, None);
    let id = |name: &str| TodoId::new(name).expect("an id");
    let left = prodrome_todo::event::Left::new(0.5).expect("a part");
    let at = Datetime::new(2026, 9, 4, 9, 0, 0, 0).expect("an instant");
    let cost: TodoEvent =
        prodrome_todo::event::mk_cost_revised("sweep", at, "ada", id("calm"), left, "")
            .expect("a cost");
    store_in_the_old_form(&root.join("events-work"))
        .append(Both::of(Side::Left(Then::Todo(Box::new(cost)))))
        .expect("the cost is written");

    let size = || {
        std::fs::read_dir(root.join("events/objects"))
            .expect("objects")
            .count()
    };
    let before = size();
    let (ok, said) = run(&instance, &["todos", "migrate-costs"]);
    assert!(!ok && said.contains("work: no chain was written"), "{said}");
    assert_eq!(size(), before, "life could move, and waits for work");
}
