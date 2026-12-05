//! The background class of a script a person runs at a terminal (`scripts/background.sh`), run
//! as the real file against stub `systemd-run` and `grep` programs, and the entry scripts that
//! must call it before their first heavy command.

use super::world::path_ahead;
use super::{Scratch, repo};
use std::path::Path;
use std::process::Command;

/// A script that sources the helper, enters the class and then records what it runs as.
const PROBE: &str = r#"#!/usr/bin/env bash
. "$REPO/scripts/background.sh"
background "$0" "$@"
echo "ran nice=$(nice) io=$(ionice) args=$*" >>"$OUT"
"#;

/// Runs the probe with `bin` ahead of the real `PATH`; the stub `grep` answers whether this
/// process already sits in the background slice, so the test does not depend on where it runs.
fn run(scratch: &Path, bin: &Path, in_class: bool) -> String {
    let script = scratch.join("probe.sh");
    suzatary_testkit::write_program(&script, PROBE.as_bytes());
    let _ = suzatary_testkit::fake_program(
        bin,
        "grep",
        if in_class {
            "#!/bin/sh\nexit 0\n"
        } else {
            "#!/bin/sh\nexit 1\n"
        },
    );
    let out = scratch.join("out");
    let status = Command::new(&script)
        .args(["one", "two"])
        .env("PATH", path_ahead(&bin))
        .env("REPO", repo())
        .env("OUT", &out)
        .env("LOG", scratch.join("log"))
        .status()
        .expect("the probe runs");
    assert!(status.success());
    std::fs::read_to_string(out).unwrap_or_default()
}

fn logged(scratch: &Path) -> Vec<String> {
    std::fs::read_to_string(scratch.join("log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// A `systemd-run` whose probe call succeeds and whose real one only records what it was asked
/// to run.
const RECORDING: &str = "#!/bin/sh\necho \"$*\" >>\"$LOG\"\n";

/// A script that enters the class runs niced with idle I/O: in the background slice when the
/// user has a scope (its own body only inside the scope), as it is without one, and where it is
/// when it already sits in the slice.
#[test]
fn a_script_runs_in_the_background_slice_niced_with_idle_io() {
    for (name, systemd_run, in_class, ran_ends, scoped) in [
        ("scope", RECORDING, false, "", true),
        (
            "no-scope",
            "#!/bin/sh\nexit 1\n",
            false,
            "nice=19 io=idle args=one two",
            false,
        ),
        ("in-slice", RECORDING, true, "args=one two", false),
    ] {
        let scratch = Scratch::new(&format!("background-{name}"));
        let bin = scratch.join("bin");
        let _ = suzatary_testkit::fake_program(&bin, "systemd-run", systemd_run);
        let ran = run(&scratch, &bin, in_class);
        assert!(
            ran.trim_end().ends_with(ran_ends) && (!ran_ends.is_empty() || ran.is_empty()),
            "{name}: {ran}"
        );
        let slice = "--user --scope --quiet --slice=suzatary-background.slice";
        let script = scratch.join("probe.sh");
        let scope: Vec<String> = if scoped {
            vec![
                format!("{slice} -- true"),
                format!(
                    "{slice} -- nice -n 19 ionice -c 3 {} one two",
                    script.display()
                ),
            ]
        } else {
            Vec::new()
        };
        assert_eq!(logged(&scratch), scope, "{name}");
    }
}

/// The scripts a person runs at a terminal that build or test. A new one that does is added here,
/// and is then held to the same order.
const ENTRIES: [&str; 4] = [
    "scripts/train.sh",
    "scripts/deploy.sh",
    "scripts/merge-gate.sh",
    "scripts/app-build.sh",
];

#[test]
fn an_entry_script_enters_the_background_class_before_it_runs_anything_heavy() {
    for entry in ENTRIES {
        let text = std::fs::read_to_string(repo().join(entry)).expect("the entry reads");
        let code: Vec<&str> = text
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .collect();
        let enters = code
            .iter()
            .position(|line| line.trim_start().starts_with("background "))
            .unwrap_or_else(|| panic!("{entry} never calls `background`"));
        assert!(
            code.iter()
                .any(|line| line.contains("scripts/background.sh")
                    || line.contains("/background.sh")),
            "{entry} does not source scripts/background.sh"
        );
        let heavy = code[..enters].iter().find(|line| {
            ["cargo", "nix", "rustc", "chromium"]
                .iter()
                .any(|word| line.contains(word))
        });
        assert!(
            heavy.is_none(),
            "{entry} names {heavy:?} before it enters the class"
        );
    }
}
