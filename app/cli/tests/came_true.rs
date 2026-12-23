//! `suzatary todos replay --moves` through the real binary over a small store: a link that came
//! true, one that did not, and one whose goal was never judged after its action closed.

use std::collections::BTreeMap;
use std::path::Path;

use prodrome_data::event::TodoId;
use prodrome_data::level::{Likelihood, Share};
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

/// The action `id` closes `share` of what `goal` lacks, and is completed on day 3.
fn close(root: &Path, id: &str, goal: &str, share: f64) {
    let store = open(
        root.join("events"),
        prodrome_data::policy::Untrusted::none(),
    );
    write(root, id, "todo", 1, 0.75);
    let moves = BTreeMap::from([(
        TodoId::new(goal).expect("an id"),
        Move {
            bound: Bound::Closes {
                share: Share::new(share).expect("a share"),
            },
            likelihood: Likelihood::CERTAIN,
        },
    )]);
    let effects = mk_effects_revised::<Record>(id, at(2), "ada", Effects::Open { moves }, "moves")
        .expect("valid");
    append_to(&store, GENESIS, stored(effects)).expect("appends");
    let done = mk_completed::<Record>(id, at(3), "ada", "").expect("valid");
    append_to(&store, GENESIS, stored(done)).expect("appends");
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
fn links_that_came_true_did_not_or_are_unknown_are_counted() {
    let root = scratch("moves-came-true");
    a_chain(&root);
    for situation in ["calm", "quiet", "roof"] {
        write(&root, situation, "situation", 1, 0.3);
    }
    // Each goal stands at 0.3, so half of what it lacks takes it to 0.65.
    for (id, goal) in [
        ("paintwalls", "quiet"),
        ("fixgutter", "calm"),
        ("tilesroof", "roof"),
    ] {
        close(&root, id, goal, 0.5);
    }
    // Judged when its action was completed, which is no answer to what the completion did.
    write(&root, "roof", "situation", 3, 0.7);
    write(&root, "quiet", "situation", 5, 0.8);
    write(&root, "calm", "situation", 6, 0.4);
    // A level written after the week is past is not read.
    write(&root, "roof", "situation", 12, 0.7);

    let printed = read(&root, &["--at", "2026-09-20T00:00:00"]);
    let lines: Vec<&str> = printed.lines().collect();
    assert_eq!(
        lines[1..],
        [
            "life",
            "  all: known 2, came true 1, unknown 1, share 0.50, gap -0.05",
            "  calm: known 1, came true 0, unknown 0, share 0.00, gap -0.25",
            "  quiet: known 1, came true 1, unknown 0, share 1.00, gap +0.15",
            "  roof: known 0, came true 0, unknown 1, share -, gap -",
        ]
    );
}
