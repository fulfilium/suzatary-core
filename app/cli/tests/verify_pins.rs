//! `verify --pins` through the real binary over a generated chain: it passes on a chain that holds
//! its pin, and names the finding, by chain and entity, where the stored format, the DAG, the pin
//! or a price does not hold. This verb is what stands between a candidate build and a
//! deployment's stores, so each kind of finding is pinned on its own.

use std::path::{Path, PathBuf};
use std::process::Output;

use prodrome_data::event::{Hash, parents_of};
use prodrome_data::literal::Datetime;
use suzatary_record::record::{
    ChainEvent, EventStore, GENESIS, MarkupSource, TodoEvent, mk_authored, stored,
};

use super::todos::{a_chain, an_instance, scratch};

fn at(day: u32) -> Datetime {
    Datetime::new(2026, 9, day, 9, 0, 0, 0).expect("a real instant")
}

fn store(root: &Path) -> EventStore {
    suzatary_record::record::open(
        root.join("events"),
        prodrome_data::policy::Untrusted::none(),
    )
}

fn append(root: &Path, event: TodoEvent) -> Hash {
    suzatary_store::store::append_to(&store(root), GENESIS, stored(event)).expect("appends")
}

/// The fixture's chain with one of its todos resolved, so the claim on a resolved todo's price is
/// not vacuous, and its pin recorded; with the completion's name, a head
/// that rests on what it completes.
fn pinned(name: &str) -> (PathBuf, PathBuf, Hash) {
    let root = scratch(name);
    a_chain(&root);
    let done = append(
        &root,
        prodrome_todo::event::mk_completed("parkingpermit", at(2), "ada", "").expect("an event"),
    );
    let instance = an_instance(&root);
    let recorded = run(&instance, &["prodrome", "record", "--pins"]);
    assert!(recorded.status.success(), "{}", said(&recorded));
    (root, instance, done)
}

fn run(instance: &Path, args: &[&str]) -> Output {
    crate::binary::suzatary()
        .args(["--instance", &instance.to_string_lossy()])
        .args(args)
        .output()
        .expect("the binary runs")
}

fn said(output: &Output) -> String {
    format!(
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// `verify --pins` ends non-zero and its findings name `want`.
fn refused(instance: &Path, want: &str) {
    let verified = run(instance, &["verify", "--pins"]);
    assert!(!verified.status.success(), "it passed: {}", said(&verified));
    let stderr = String::from_utf8_lossy(&verified.stderr);
    assert!(stderr.contains(want), "no {want:?} in: {stderr}");
}

fn object(root: &Path, name: &Hash) -> PathBuf {
    root.join("events/objects")
        .join(format!("{}.py", name.as_str()))
}

#[test]
fn a_chain_that_holds_its_pin_verifies_and_one_never_pinned_does_not() {
    let root = scratch("pins-never-recorded");
    a_chain(&root);
    let never = an_instance(&root);
    refused(&never, "no pins recorded");

    let (root, instance, done) = pinned("pins-hold");
    let pins = std::fs::read_to_string(root.join("pins.toml")).expect("the pins are recorded");
    assert!(pins.contains(done.as_str()), "{pins}");
    let verified = run(&instance, &["verify", "--pins"]);
    assert!(verified.status.success(), "{}", said(&verified));
    assert!(
        String::from_utf8_lossy(&verified.stdout).contains("pins: life OK"),
        "{}",
        said(&verified)
    );
}

#[test]
fn an_object_whose_bytes_its_name_does_not_hash_is_a_stored_format_finding() {
    let (root, instance, done) = pinned("pins-stored-format");
    let bytes = std::fs::read(object(&root, &done)).expect("the head's file");
    let wrong = Hash::new("0".repeat(64)).expect("a name");
    std::fs::write(object(&root, &wrong), bytes).expect("a misnamed copy");
    refused(&instance, &format!("life: store: tampered {wrong}"));
}

#[test]
fn an_object_whose_parent_is_gone_is_a_dag_finding() {
    let (root, instance, done) = pinned("pins-dag");
    let parents = parents_of(&store(&root).dag().expect("reads").objects()[&done]);
    let parent = parents
        .first()
        .expect("the completion rests on what it completes");
    std::fs::remove_file(object(&root, parent)).expect("the parent removed");
    refused(&instance, "life: store: broken");
}

#[test]
fn a_pinned_head_the_chain_no_longer_reads_is_a_pin_finding() {
    let (root, instance, pinned) = pinned("pins-lost");
    std::fs::remove_file(object(&root, &pinned)).expect("the head removed");
    refused(
        &instance,
        &format!("life: pin: pinned head {pinned} is no object it reads"),
    );
}

fn authored(todo: &str, day: u32, term: prodrome_term::term::Term) -> TodoEvent {
    mk_authored(
        todo,
        at(day),
        "ada",
        "todo",
        at(day),
        MarkupSource::escaped("A todo of the test"),
        term,
        vec!["a reason".to_owned()],
        "home",
        "",
        MarkupSource::empty(),
        None,
        Vec::new(),
        Vec::new(),
        "",
    )
    .expect("valid")
}

/// SPEC §2: a `Woven` has two or more parents and its event may be present, so a legacy chain
/// an older build wove with an event in it holds its pin.
#[test]
fn a_legacy_chain_holding_an_event_woven_over_two_parents_holds_its_pin() {
    use prodrome_data::event::{canonical_envelope, mk_sealed, mk_woven, seal_hash};

    let root = scratch("pins-woven-event");
    let objects = root.join("events/objects");
    std::fs::create_dir_all(&objects).expect("a store");
    let write = |envelope: &prodrome_data::event::Envelope<ChainEvent>| {
        let name = seal_hash(envelope);
        std::fs::write(object(&root, &name), canonical_envelope(envelope)).expect("an object");
        name
    };
    let flat = |value| prodrome_term::fpl::mk_flat(value).expect("a term");
    let first = write(&mk_sealed(
        None,
        stored(authored("parkingpermit", 1, flat(0.75))),
    ));
    let left = write(&mk_sealed(
        Some(first.clone()),
        stored(authored("left", 2, flat(0.6))),
    ));
    let right = write(&mk_sealed(
        Some(first),
        stored(authored("right", 2, flat(0.8))),
    ));
    write(
        &mk_woven(
            vec![left, right],
            Some(stored(
                prodrome_todo::event::mk_completed("parkingpermit", at(3), "ada", "")
                    .expect("an event"),
            )),
        )
        .expect("two parents"),
    );
    let instance = an_instance(&root);
    let verified = run(&instance, &["verify"]);
    assert!(verified.status.success(), "{}", said(&verified));
    let recorded = run(&instance, &["prodrome", "record", "--pins"]);
    assert!(recorded.status.success(), "{}", said(&recorded));
    let verified = run(&instance, &["verify", "--pins"]);
    assert!(verified.status.success(), "{}", said(&verified));
}

#[test]
fn a_function_that_does_not_link_is_a_price_finding() {
    let (root, instance, _) = pinned("pins-price");
    append(
        &root,
        authored(
            "waitsonnothing",
            3,
            prodrome_term::fpl::mk_ref("nosuchtodo".to_owned()).expect("a term"),
        ),
    );
    refused(
        &instance,
        "life: price: the function of waitsonnothing does not link",
    );
}
