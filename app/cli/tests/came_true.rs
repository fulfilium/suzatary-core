//! `suzatary todos replay --moves` through the real binary over a small store: a gain that came
//! true, one that did not, a cost that came true and a gain whose situation was never written
//! after its action closed.

use std::collections::BTreeMap;
use std::path::Path;

use prodrome_data::event::TodoId;
use prodrome_data::level::{Level, Likelihood};
use prodrome_data::literal::Datetime;
use prodrome_data::moves::{Bound, Move};
use prodrome_term::fpl;
use prodrome_todo::event::{Effects, mk_completed, mk_effects_revised};
use suzatary_record::record::{GENESIS, MarkupSource, Record, mk_authored, open, stored};
use suzatary_store::store::append_to;

use super::todos::{a_chain, an_instance, scratch};

fn at(day: u32) -> Datetime {
    Datetime::new(2026, 9, day, 9, 0, 0, 0).expect("a real instant")
}

/// A record of `kind` written on `day`, with the level `level` as its term.
fn write(root: &Path, id: &str, kind: &str, day: u32, level: f64) {
    let store = open(
        root.join("events"),
        prodrome_data::policy::Untrusted::none(),
    );
    let record = mk_authored(
        id,
        at(day),
        "ada",
        kind,
        at(1),
        MarkupSource::escaped("A title"),
        fpl::mk_flat(level).expect("a term"),
        vec!["a reason".to_owned()],
        "",
        MarkupSource::empty(),
        None,
        Vec::new(),
        Vec::new(),
        "",
    )
    .expect("valid");
    append_to(&store, GENESIS, stored(record)).expect("appends");
}

/// The action `id` moves `situation` as `bound` with `likelihood`, and is completed on day 3.
fn close(root: &Path, id: &str, situation: &str, bound: Bound, likelihood: f64) {
    let store = open(
        root.join("events"),
        prodrome_data::policy::Untrusted::none(),
    );
    write(root, id, "todo", 1, 0.75);
    let moves = BTreeMap::from([(
        TodoId::new(situation).expect("an id"),
        Move {
            bound,
            likelihood: Likelihood::new(likelihood).expect("a likelihood"),
        },
    )]);
    let effects = mk_effects_revised::<Record>(id, at(2), "ada", Effects::Open { moves }, "moves")
        .expect("valid");
    append_to(&store, GENESIS, stored(effects)).expect("appends");
    let done = mk_completed::<Record>(id, at(3), "ada", "").expect("valid");
    append_to(&store, GENESIS, stored(done)).expect("appends");
}

fn level(value: f64) -> Level {
    Level::new(value).expect("a level")
}

fn read(root: &Path, args: &[&str]) -> String {
    let instance = an_instance(root);
    let output = crate::binary::keyed()
        .args(["--instance", &instance.to_string_lossy()])
        .args([
            "todos",
            "replay",
            "--moves",
            "--from",
            "2026-09-01T00:00:00",
        ])
        .args(args)
        .output()
        .expect("the binary runs");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("text")
}

#[test]
fn moves_that_came_true_did_not_or_are_unknown_are_counted() {
    let root = scratch("moves-came-true");
    a_chain(&root);
    for situation in ["calm", "damp", "quiet", "roof"] {
        write(&root, situation, "situation", 1, 0.3);
    }
    close(
        &root,
        "paintwalls",
        "quiet",
        Bound::AtLeast { level: level(0.8) },
        0.5,
    );
    close(
        &root,
        "fixgutter",
        "calm",
        Bound::AtLeast { level: level(0.9) },
        1.0,
    );
    close(
        &root,
        "drystore",
        "damp",
        Bound::AtMost { level: level(0.2) },
        1.0,
    );
    close(
        &root,
        "tilesroof",
        "roof",
        Bound::AtLeast { level: level(0.7) },
        1.0,
    );
    // The levels a close writes stand at the close itself, and no reading counts them.
    write(&root, "roof", "situation", 3, 0.7);
    write(&root, "quiet", "situation", 5, 0.8);
    write(&root, "calm", "situation", 6, 0.4);
    write(&root, "damp", "situation", 4, 0.1);
    // A level written after the week is past is not read.
    write(&root, "roof", "situation", 12, 0.7);

    let printed = read(&root, &["--at", "2026-09-20T00:00:00"]);
    let lines: Vec<&str> = printed.lines().collect();
    assert_eq!(
        lines[1..],
        [
            "life",
            "  all gains: known 2, came true 1, unknown 1, share 0.50, gap -0.25, weighted gap -0.33, brier 0.62, base 0.25",
            "  all costs: known 1, came true 1, unknown 0, share 1.00, gap -0.10, weighted gap -0.10, brier 0.00, base 0.00",
            "  calm gains: known 1, came true 0, unknown 0, share 0.00, gap -0.50, weighted gap -0.50, brier 1.00, base 0.00",
            "  damp costs: known 1, came true 1, unknown 0, share 1.00, gap -0.10, weighted gap -0.10, brier 0.00, base 0.00",
            "  quiet gains: known 1, came true 1, unknown 0, share 1.00, gap +0.00, weighted gap +0.00, brier 0.25, base 0.00",
            "  roof gains: known 0, came true 0, unknown 1, share -, gap -, weighted gap -, brier -, base -",
        ]
    );
}
