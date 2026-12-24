//! The verdict table's laws: its reading (law 1), its stored rows (law 7), the data a row is judged
//! at, and the tool's independence of every tree it judges (law 9).

use proptest::prelude::*;
use std::fmt::Write;
use std::process::Command;
use suzatary_tooling::data::Data;
use suzatary_tooling::data_tree::DataTree;
use suzatary_tooling::gate::Gate;
use suzatary_tooling::instant::Instant;
use suzatary_tooling::oid::Oid;
use suzatary_tooling::supervisor::Status;
use suzatary_tooling::{Ended, Outcome, Reading, Row, Table};

const READINGS: [Reading; 4] = [
    Reading::Unjudged,
    Reading::Agreed(Outcome::Green),
    Reading::Agreed(Outcome::Red),
    Reading::Finding,
];

fn outcome() -> impl Strategy<Value = Outcome> {
    prop_oneof![Just(Outcome::Green), Just(Outcome::Red)]
}

fn oid() -> impl Strategy<Value = Oid> {
    "[0-9a-f]{40}".prop_map(|text| Oid::parse(&text).expect("40 hexadecimal digits"))
}

/// Instants up to the year 2514, past any row this table will hold.
fn instant() -> impl Strategy<Value = Instant> {
    (0u64..1 << 34).prop_map(Instant)
}

/// The data whose digest is `seed` forty times, read as the table reads it.
fn data_of(seed: &str) -> Data {
    let zero = "0".repeat(40);
    let line = format!("ok {zero} 1970-01-01T00:00:00Z data:{}", seed.repeat(40));
    Row::parse(&line).expect("a row").data
}

/// A row at one of two data, so generated rows share one often.
fn row() -> impl Strategy<Value = Row> {
    let data = prop_oneof![Just("a"), Just("b")].prop_map(data_of);
    (outcome(), oid(), instant(), data).prop_map(|(outcome, commit, at, data)| Row {
        outcome,
        commit,
        at,
        data,
    })
}

/// A file as the tool prints its rows.
fn printed(rows: &[Row]) -> String {
    rows.iter().fold(String::new(), |mut file, row| {
        let _ = writeln!(file, "{row}");
        file
    })
}

/// A scratch directory of the test's own, under the target directory, emptied first.
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

/// Law 1: the reading of a key is the join of its rows' outcomes in the diamond; no row reads
/// unjudged, and the join is a semilattice.
#[test]
fn law_1_a_reading_is_the_join_of_its_rows() {
    for a in READINGS {
        assert_eq!(a.join(a), a, "idempotent");
        assert_eq!(a.join(Reading::Unjudged), a, "unjudged is the bottom");
        assert_eq!(
            a.join(Reading::Finding),
            Reading::Finding,
            "finding absorbs"
        );
        for b in READINGS {
            assert_eq!(a.join(b), b.join(a), "commutative");
            for c in READINGS {
                assert_eq!(a.join(b).join(c), a.join(b.join(c)), "associative");
            }
        }
    }
    proptest!(|(rows in prop::collection::vec(row(), 0..6), more in prop::collection::vec(row(), 0..6))| {
        let both: Vec<Row> = rows.iter().chain(&more).cloned().collect();
        prop_assert_eq!(
            Reading::of_rows(&both),
            Reading::of_rows(&rows).join(Reading::of_rows(&more))
        );
    });
}

/// A half is green only where its leader's status was read, and was 0, whatever the others of its
/// group answered.
#[test]
fn a_green_end_needs_a_leader_status_of_0_read() {
    proptest!(|(answers in prop::collection::vec((any::<bool>(), any::<u8>()), 0..8))| {
        let mut status = Status::Unread;
        for (leader, code) in answers {
            status = status.reaped(leader, code);
        }
        if Ended::of(status) == Ended::Judged(Outcome::Green) {
            prop_assert_eq!(status, Status::Read(0));
        }
    });
}

/// Law 7: a file of rows prints and parses to itself, an instant prints as `date -u +%FT%TZ`
/// prints it, and the table only appends, and reads a tree at one data as the join of the outcomes
/// written there.
#[test]
fn law_7_the_table_reads_back_the_rows_it_wrote() {
    proptest!(|(rows in prop::collection::vec(row(), 0..8))| {
        prop_assert_eq!(Row::parse_all(&printed(&rows)).expect("its own print"), rows);
    });
    let (digest, commit) = ("c".repeat(40), "0".repeat(40));
    let kept = format!("ok {commit} 2026-11-21T10:03:00Z data:{digest}");
    assert_eq!(Row::parse(&kept).expect("it parses").to_string(), kept);
    proptest!(ProptestConfig::with_cases(32), |(at in instant())| {
        let date = Command::new("date")
            .args(["-u", "-d", &format!("@{}", at.0), "+%FT%TZ"])
            .output()
            .expect("date runs");
        let printed = String::from_utf8_lossy(&date.stdout).trim().to_owned();
        prop_assert_eq!(printed, at.to_string());
        prop_assert_eq!(Instant::parse(&at.to_string()).expect("its own print"), at);
    });
    for refused in [
        "ok".to_owned(),
        "ok x y".to_owned(),
        format!("passed {commit} 2026-11-19T10:03:00Z data:{digest}"),
        format!("ok 1234 2026-11-19T10:03:00Z data:{digest}"),
        format!("ok {commit} 2026-11-19T10:03:00Z"),
        format!("ok {commit} 2026-11-19T10:03:00Z {digest}"),
        format!("ok {commit} 2026-11-19T10:03:00Z data:1234"),
    ] {
        assert!(Row::parse(&refused).is_err(), "{refused}");
    }
    for refused in [
        "2026-02-30T00:00:00Z",
        "2026-11-19T24:00:00Z",
        "2026-11-19 10:03:00Z",
    ] {
        assert!(Instant::parse(refused).is_err(), "{refused}");
    }
    assert!(Row::parse_all(&kept).is_err(), "a torn last line");

    let gates = scratch("law-7");
    let table = Table::at(&gates, &Gate::merge_gate());
    proptest!(ProptestConfig::with_cases(32), |(tree in oid(), rows in prop::collection::vec(row(), 0..6))| {
        let file = gates.join(format!("merge-gate/live-full/{tree}"));
        for (n, row) in rows.iter().enumerate() {
            table.write(&tree, row).expect("the row is written");
            prop_assert_eq!(std::fs::read_to_string(&file).expect("written"), printed(&rows[..=n]));
        }
        for data in ["a", "b"].map(data_of) {
            let there = rows.iter().filter(|row| row.data == data);
            let joined = there.fold(Reading::Unjudged, |all, row| all.join(Reading::Agreed(row.outcome)));
            prop_assert_eq!(table.read(&tree, &data).expect("it reads"), joined);
        }
    });
}

fn write_file(root: &std::path::Path, rel: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
    std::fs::write(path, "x").expect("a file");
}

/// A data tree that holds the git repository and the store its instance file declares.
fn a_data_tree(name: &str) -> (std::path::PathBuf, DataTree) {
    let root = scratch(name);
    write_file(&root, ".git/HEAD");
    std::fs::create_dir_all(root.join("events")).expect("a store directory");
    let file = "[[chains]]\nname = \"life\"\nevents = \"events\"\n";
    std::fs::write(root.join("instance.toml"), file).expect("an instance file");
    let tree = DataTree::parse(&root.join("instance.toml")).expect("a data tree");
    (root, tree)
}

/// The gate refuses an instance file whose directory is no data tree, and names what is missing,
/// before any live step costs an hour: no store directory, no git repository.
#[test]
fn an_instance_file_that_is_no_data_tree_is_refused_by_name() {
    let (root, tree) = a_data_tree("data-tree-refusal");
    assert_eq!(tree.root(), root.canonicalize().expect("a root"));
    let file = "[[chains]]\nname = \"life\"\nevents = \"events\"\n";
    let bare = |name: &str| {
        let dir = scratch(name);
        std::fs::write(dir.join("instance.toml"), file).expect("an instance file");
        dir
    };
    let no_stores = bare("data-tree-no-stores");
    write_file(&no_stores, ".git/HEAD");
    let refused = DataTree::parse(&no_stores.join("instance.toml")).expect_err("no store");
    assert!(
        refused.to_string().contains("none of its stores exists"),
        "{refused}"
    );
    let no_git = bare("data-tree-no-git");
    std::fs::create_dir_all(no_git.join("events")).expect("a store directory");
    let refused = DataTree::parse(&no_git.join("instance.toml")).expect_err("no git");
    assert!(
        refused.to_string().contains("no git repository"),
        "{refused}"
    );
}

/// The live half's data: its digest moves with an object of a store under the data root and with
/// nothing else there, and no data tree at all is the digest of no object.
#[test]
fn the_data_digest_moves_with_the_stores_objects_alone() {
    let (root, tree) = a_data_tree("data-digest");
    let digest = || Data::now(Some(&tree)).expect("the stores read");
    let none = Data::now(None).expect("no stores");
    assert_eq!(digest(), none, "an empty store is the digest of no object");
    write_file(&root, &format!("events/objects/{}.py", "a".repeat(64)));
    let one = digest();
    assert_ne!(one, none);
    for beside in [
        "events/lock".to_owned(),
        "local/mail.json".to_owned(),
        "events/objects/README.md".to_owned(),
        format!(".git/objects/{}.py", "b".repeat(64)),
        format!("events/{}.py", "c".repeat(64)),
    ] {
        write_file(&root, &beside);
        assert_eq!(digest(), one, "{beside} moves no digest");
    }
    write_file(&root, &format!("inbox/objects/{}.py", "d".repeat(64)));
    assert_ne!(digest(), one, "another store's object moves it");
}

/// Law 9: the tool depends on no member of the workspace, of any kind, so the train never links a leak
/// matcher, or any code, from a tree it judges.
#[test]
fn law_9_the_tool_depends_on_no_workspace_member() {
    let out = Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--offline",
            "--manifest-path",
        ])
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../Cargo.toml"))
        .output()
        .expect("cargo metadata runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let metadata: serde_json::Value = serde_json::from_slice(&out.stdout).expect("cargo's JSON");
    let packages = metadata["packages"].as_array().expect("its packages");
    let members: Vec<&str> = packages.iter().filter_map(|p| p["name"].as_str()).collect();
    let tooling = packages
        .iter()
        .find(|p| p["name"] == env!("CARGO_PKG_NAME"))
        .expect("the tool is a member");
    let named: Vec<&str> = tooling["dependencies"]
        .as_array()
        .expect("its dependencies")
        .iter()
        .filter_map(|d| d["name"].as_str())
        .filter(|name| members.contains(name))
        .collect();
    assert!(named.is_empty(), "the tool links the members {named:?}");
}
