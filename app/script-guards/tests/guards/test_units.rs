//! The gate's cargo runner (`scripts/test-units.sh`) decides a test step's verdict: the runner only
//! queues, so a run `--wait` never starts would pass the step unseen. Each queued run must run, in
//! the directory and environment cargo gave it, and one failure must fail the pool, whether or not
//! the last runs' times are kept.

use super::scratch::{Scratch, repo};
use std::path::Path;
use std::process::Command;

/// A test executable: it says where it ran and what `MARK` held, and exits with its argument.
const EXECUTABLE: &str = "#!/bin/sh\necho \"ran in $(pwd) with $MARK\"\nexit \"$1\"\n";

fn units(pool: &Path, durations: &Path) -> Command {
    let mut command = Command::new(repo().join("scripts/test-units.sh"));
    command
        .env("SUZATARY_TEST_POOL", pool)
        .env("SUZATARY_TEST_DURATIONS", durations)
        .env_remove("SUZATARY_GATE_UNITS");
    command
}

/// Queues the three runs as cargo would, each from its own package directory, and waits.
fn queue_and_wait(scratch: &Path, round: &str, durations: &Path) -> (i32, String) {
    let pool = scratch.join(round);
    std::fs::create_dir(&pool).expect("the pool");
    for (package, code) in [("alpha", "0"), ("beta", "3"), ("gamma", "0")] {
        let dir = scratch.join(package);
        let queued = units(&pool, durations)
            .current_dir(&dir)
            .env("CARGO_PKG_NAME", package)
            .env("MARK", format!("{package}-mark"))
            .args([dir.join("all-0123456789abcdef").as_os_str(), code.as_ref()])
            .output()
            .expect("the runner runs");
        assert!(queued.status.success(), "the runner queues: {queued:?}");
    }
    let waited = units(&pool, durations)
        .env_remove("MARK")
        .args(["--wait".as_ref(), pool.as_os_str()])
        .output()
        .expect("the wait runs");
    let said = String::from_utf8_lossy(&waited.stdout).into_owned()
        + &String::from_utf8_lossy(&waited.stderr);
    (waited.status.code().expect("an exit code"), said)
}

#[test]
fn every_queued_run_runs_where_cargo_ran_it_and_one_failure_fails_the_pool() {
    let scratch = Scratch::new("test-units");
    for package in ["alpha", "beta", "gamma"] {
        let dir = scratch.join(package);
        std::fs::create_dir(&dir).expect("a package directory");
        let executable = dir.join("all-0123456789abcdef");
        std::fs::write(&executable, EXECUTABLE).expect("the executable");
        let status = Command::new("chmod")
            .arg("+x")
            .arg(&executable)
            .status()
            .expect("chmod runs");
        assert!(status.success());
    }
    let durations = scratch.join("kept/durations/test");
    // A time kept for an executable that no longer exists is dropped when the record is written.
    std::fs::create_dir_all(durations.parent().expect("a directory")).expect("the directory");
    std::fs::write(&durations, "renamed all\t5\n").expect("an old record");
    for round in ["first", "second"] {
        let (code, said) = queue_and_wait(&scratch, round, &durations);
        assert_eq!(code, 101, "{round}: a failed run fails the pool: {said}");
        for package in ["alpha", "beta", "gamma"] {
            let ran = format!(
                "ran in {} with {package}-mark",
                scratch.join(package).display()
            );
            assert!(said.contains(&ran), "{round}: {package} ran: {said}");
        }
        assert!(said.contains("test-units: beta all exited 3"), "{said}");
        let kept = std::fs::read_to_string(&durations).expect("the times are kept");
        let names: Vec<&str> = kept
            .lines()
            .filter_map(|line| line.split_once('\t').map(|(name, _)| name))
            .collect();
        assert_eq!(
            names.len(),
            3,
            "{round}: one time a run, none for a renamed one: {kept}"
        );
        for name in ["alpha all", "beta all", "gamma all"] {
            assert!(names.contains(&name), "{round}: {name} timed: {kept}");
        }
    }
}
