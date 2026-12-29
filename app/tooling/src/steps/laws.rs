//! The selection's decisions that a skipped step would hide: a fault in a step a change should
//! have run reaches master.

use super::table::STEPS;
use super::{Checkout, Halves, Moved, Selection, affected};

fn named(changed: &[&str]) -> Vec<&'static str> {
    let checkout = Checkout {
        other_members: Vec::new(),
        own_tests: vec!["app/api/tests/inbox_rule.rs".to_owned()],
    };
    let changed: Vec<String> = changed.iter().map(|p| (*p).to_owned()).collect();
    let all = Selection::of(Halves::Both, Vec::new()).expect("every step");
    affected(&all, &checkout, &changed)
        .into_iter()
        .filter(|(_, moved)| *moved != Moved::Beside)
        .map(|(name, _)| name)
        .collect()
}

/// A change to the table moves every kept step, as a change to merge-gate.sh does, though the web
/// steps skip `app/tooling/src`.
#[test]
fn a_change_to_the_table_moves_every_kept_step() {
    let kept: Vec<&str> = STEPS
        .iter()
        .filter(|s| s.reads != super::Reads::Unkept)
        .map(|s| s.name)
        .collect();
    assert_eq!(named(&["app/tooling/src/steps/table.rs"]), kept);
    assert_eq!(named(&["scripts/merge-gate.sh"]), kept);
}

/// A step kept by web-inputs' outputs moves with what builds them, which its own paths skip.
#[test]
fn a_step_kept_by_the_outputs_moves_with_what_builds_them() {
    let moved = named(&["app/wasm/src/lib.rs"]);
    for step in ["web-inputs", "web-test", "build-web", "e2e", "nix-web"] {
        assert!(moved.contains(&step), "{step}: {moved:?}");
    }
}

/// A crate's test file is in no program a scene opens, and its code is.
#[test]
fn a_crates_own_test_moves_no_step_of_the_web() {
    let web = ["web-inputs", "web-test", "build-web", "e2e", "nix-web"];
    let of_web = |path: &str| -> Vec<&str> {
        named(&[path])
            .into_iter()
            .filter(|s| web.contains(s))
            .collect()
    };
    assert_eq!(of_web("app/api/tests/inbox_rule.rs"), [""; 0]);
    assert_eq!(of_web("app/api/src/inbox.rs"), web);
}
