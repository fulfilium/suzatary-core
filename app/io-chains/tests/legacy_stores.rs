//! Stores written before change identity, read by this build.
//!
//! `app/io-chains/tests/fixtures/legacy/` was written by the core that sealed every append on the tips
//! and is never regenerated: every line of `legacy/readings.txt` that is not a conflict must read
//! the same forever.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use prodrome_data::event::{Actor, Hash};
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_data::schema::Schema;
use prodrome_todo::event::{mk_completed, mk_reopened};
use suzatary_io_chains::objects::Objects;
use suzatary_record::record::{ChainEvent, stored};
use suzatary_signatures::believed::ChainSides as _;
use suzatary_store::store::Prodrome;
use suzatary_store::store::Reads as _;

const CHAINS: [&str; 4] = ["events", "events-suzatary", "events-triage", "conflicted"];

fn legacy() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/legacy")
}

fn policy() -> Untrusted {
    Untrusted::of([Actor::new("triage").expect("an actor")])
}

fn chain(root: &Path) -> Objects<ChainEvent> {
    Objects::chain(suzatary_record::record::open(root.to_path_buf(), policy()))
}

/// A day after the store's last event, so every reading is of the whole store.
fn after<E: Schema>(store: &dyn Prodrome<E>) -> Datetime {
    let last = store
        .events()
        .expect("reads")
        .iter()
        .map(E::at)
        .max()
        .expect("an event");
    let day = prodrome_data::instant::instant_of(last) + chrono::Duration::days(1);
    prodrome_data::instant::datetime_of(day).expect("an instant")
}

fn names(names: &[Hash]) -> String {
    names
        .iter()
        .map(|name| &name.as_str()[..12])
        .collect::<Vec<_>>()
        .join(",")
}

/// Everything a reader takes from one store: its shape, its findings, and every entry.
fn reading(
    label: &str,
    store: &dyn Prodrome<ChainEvent>,
    untrusted: &Untrusted,
    at: Datetime,
) -> String {
    let mut out = String::new();
    let objects = store.objects().expect("reads");
    let order: Vec<Hash> = objects.iter().map(|(name, _)| name.clone()).collect();
    writeln!(out, "## {label}").expect("a string");
    writeln!(out, "order {}", names(&order)).expect("a string");
    writeln!(out, "tips {}", names(&store.tips().expect("tips"))).expect("a string");
    for finding in store.verify() {
        writeln!(out, "finding {finding}").expect("a string");
    }
    let (nodes, bodies) = &*store.sides().expect("nodes");
    for entry in prodrome_reading::view::entries(nodes, bodies, at, untrusted).expect("entries") {
        let value = match entry.value() {
            Ok(Some(value)) => format!("{value:.9}"),
            Ok(None) => "absent".to_owned(),
            Err(_) => "unlinked".to_owned(),
        };
        let conflicts: Vec<String> = entry
            .conflicts
            .iter()
            .map(|(kind, writes)| format!("{}:{}", kind.as_str(), names(writes)))
            .collect();
        writeln!(
            out,
            "entry {} state={} at={} claim={} value={value} content={} conflicts={} confidence={:?}",
            entry.key.as_str(),
            entry.state(),
            entry.at(),
            entry.claimed(),
            names(entry.content()),
            conflicts.join(";"),
            entry.confidence,
        )
        .expect("a string");
    }
    out
}

/// Every store's reading, read from a copy so nothing touches the fixture.
fn readings(root: &Path) -> String {
    let mut out = String::new();
    for name in CHAINS {
        let store = chain(&root.join(name));
        out += &reading(name, &store, &policy(), after(&store));
    }
    out
}

fn copy(from: &Path, to: &Path) {
    for entry in walkdir(from) {
        let target = to.join(entry.strip_prefix(from).expect("under the root"));
        std::fs::create_dir_all(target.parent().expect("a parent")).expect("a directory");
        std::fs::copy(&entry, &target).expect("a copy");
    }
}

fn walkdir(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(root).expect("a directory") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            found.extend(walkdir(&path));
        } else {
            found.push(path);
        }
    }
    found.sort();
    found
}

fn objects(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    walkdir(root)
        .into_iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "py"))
        .map(|path| {
            let bytes = std::fs::read(&path).expect("an object");
            (path.strip_prefix(root).expect("under").to_path_buf(), bytes)
        })
        .collect()
}

#[test]
fn every_legacy_store_reads_as_it_did() {
    let dir = suzatary_testkit::scratch("legacy-stores");
    copy(&legacy(), dir.path());
    let found = readings(dir.path());
    let pinned = std::fs::read_to_string(legacy().join("readings.txt")).expect("the pin");
    assert!(
        found == pinned,
        "the legacy stores read differently:\n{found}"
    );
}

/// What ordinary writes put on a legacy chain, as bytes, and that nothing already stored moves.
#[test]
fn writes_on_a_legacy_chain() {
    let dir = suzatary_testkit::scratch("legacy-stores");
    copy(&legacy(), dir.path());
    let root = dir.path().join("events");
    let before = objects(&root);
    let store = chain(&root);
    let at = after(&store);
    let instant = Datetime::new(2026, 9, 30, 12, 0, 0, 0).expect("an instant");
    // A todo whose state was never written, then one whose completion is a legacy object. Each
    // change rests on its todo's legacy heads (the first on its `Authored`), and each is a head
    // beside the chain's tip, which nothing joins.
    let done = mk_completed("file-permit", instant, "ada", "").expect("an event");
    let reopened = mk_reopened("renew-card", instant, "ada", "").expect("an event");
    let mut written = Vec::new();
    for event in [done.clone(), reopened] {
        let name = store.append(stored(event)).expect("appends");
        assert!(store.tips().expect("tips").contains(&name), "a head");
        written.push(name);
    }
    assert_eq!(
        store.append(stored(done)).expect("a replay answers"),
        written[0],
        "a replay is the object already written"
    );

    let after = objects(&root);
    for (path, bytes) in &before {
        assert!(
            after.iter().any(|(held, now)| held == path && now == bytes),
            "{} moved",
            path.display()
        );
    }
    let fresh: Vec<&(PathBuf, Vec<u8>)> = after
        .iter()
        .filter(|(path, _)| !before.iter().any(|(held, _)| held == path))
        .collect();
    assert_eq!(fresh.len(), 2, "two changes, the replay nothing");
    let mut shown = String::new();
    for name in &written {
        let (_, bytes) = fresh
            .iter()
            .find(|(path, _)| path.ends_with(format!("{}.py", name.as_str())))
            .expect("a written object");
        let print = std::str::from_utf8(bytes).expect("text");
        writeln!(shown, "{}\n{print}", name.as_str()).expect("a string");
    }
    let pinned = std::fs::read_to_string(legacy().join("appended.txt")).expect("the pin");
    assert_eq!(shown, pinned, "the objects two writes add, in order");
    assert!(store.verify().is_empty(), "{:?}", store.verify());

    let untouched = reading("events", &chain(&root), &policy(), at);
    let pinned = std::fs::read_to_string(legacy().join("readings.txt")).expect("the pin");
    for line in untouched.lines().filter(|line| {
        line.starts_with("entry ")
            && !line.starts_with("entry file-permit ")
            && !line.starts_with("entry renew-card ")
    }) {
        assert!(pinned.contains(line), "moved after the writes: {line}");
    }
}

/// `fixtures/written-0.11/events` was written through the box's append at Prodrome 0.11.0, which
/// read it as `readings.txt` at each instant there (an instant, a todo, its reading). The box reads
/// it at the composed schema row for row the same (SPEC law 110), and so does the browser's module
/// (`suzatary-wasm`'s `a_chain_the_last_pin_wrote_reads_the_same_in_the_tab`).
#[test]
fn a_chain_the_last_pin_wrote_reads_the_same_at_the_composed_schema() {
    let written = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/written-0.11");
    let pinned = std::fs::read_to_string(written.join("readings.txt")).expect("the pin");
    let dir = suzatary_testkit::scratch("written-0.11");
    copy(&written.join("events"), dir.path());
    let store = chain(dir.path());
    let (nodes, bodies) = &*store.sides().expect("reads");
    let instants: std::collections::BTreeSet<&str> = pinned
        .lines()
        .filter_map(|line| line.split('\t').next())
        .collect();
    let mut read = Vec::new();
    for instant in instants {
        let at = prodrome_data::instant::datetime_of(
            prodrome_data::instant::parse_iso(instant).expect("an instant"),
        )
        .expect("an instant");
        for entry in prodrome_reading::view::entries(nodes, bodies, at, &policy()).expect("folds") {
            let reading = match entry.value() {
                Ok(Some(value)) => format!("{value:.12}"),
                Ok(None) => "absent".to_owned(),
                Err(why) => format!("does not link ({why})"),
            };
            read.push(format!("{instant}\t{}\t{reading}", entry.key));
        }
    }
    read.sort();
    assert_eq!(read.join("\n") + "\n", pinned);
}
