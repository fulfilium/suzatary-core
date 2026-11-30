//! `suzatary release` through the real binary, against a fixture roadmap store mounted beside an
//! upkeep chain, and a scratch checkout: the reading, the cut that writes the release file and the
//! changelog, the check a land asks before it tags, and the completions it writes.

use crate::common;

use std::path::{Path, PathBuf};

use prodrome_data::literal::Datetime;
use prodrome_term::fpl;
use suzatary_record::record::{ChainEvent, GENESIS, MarkupSource, TodoEvent, mk_authored, stored};

fn at(day: u32) -> Datetime {
    Datetime::new(2026, 9, day, 9, 0, 0, 0).expect("a real instant")
}

/// The items `suzatarytwo` composes here: three done, one cancelled, two open.
const ITEMS: [(&str, &str); 6] = [
    ("prodromemain", "done"),
    ("typedverbs", "done"),
    ("wireonce", "done"),
    ("instancesplit", "cancelled"),
    ("portsuites", "open"),
    ("calendarlinks", "open"),
];

fn authored(id: &str, body: &str, spec: prodrome_term::term::Term) -> TodoEvent {
    mk_authored(
        id,
        at(1),
        "ada",
        "todo",
        at(1),
        MarkupSource::escaped(body),
        spec,
        vec!["the fixture's".to_owned()],
        "project",
        "",
        MarkupSource::empty(),
        None,
        Vec::new(),
        Vec::new(),
        "",
    )
    .expect("a record")
}

fn roadmap(root: &Path) -> String {
    root.join("roadmap").to_string_lossy().into_owned()
}

/// The roadmap under `root`: the release, its items, the lifecycle above, and the plan beside it;
/// and the upkeep chain, holding one private todo of its own.
fn a_project_chain(root: &Path) {
    let upkeep = suzatary_record::record::open(
        root.join("events-ops"),
        prodrome_data::policy::Untrusted::none(),
    );
    suzatary_store::store::append_to(
        &upkeep,
        GENESIS,
        stored(authored(
            "opsonly",
            "a task about this box",
            fpl::mk_flat(0.7).expect("a term"),
        )),
    )
    .expect("appends");
    let store = suzatary_record::record::open(
        root.join("roadmap"),
        prodrome_data::policy::Untrusted::none(),
    );
    let append = |event| {
        suzatary_store::store::append_to(&store, GENESIS, event).expect("appends");
    };
    let mut terms = vec![fpl::mk_flat(0.6).expect("a term")];
    terms.extend(
        ITEMS
            .iter()
            .map(|(id, _)| fpl::mk_ref((*id).to_owned()).expect("a ref")),
    );
    append(stored(authored(
        "suzatarytwo",
        "Suzatary 2.0",
        fpl::mk_conj(terms, -4.0).expect("a conjunction"),
    )));
    for (id, lot) in ITEMS {
        append(stored(authored(
            id,
            &format!("the {id} item"),
            fpl::mk_flat(0.7).expect("a term"),
        )));
        let settled = match lot {
            "done" => Some(prodrome_todo::event::mk_completed(id, at(2), "ada", "")),
            "cancelled" => Some(prodrome_todo::event::mk_cancelled(id, at(2), "ada", "")),
            _ => None,
        };
        if let Some(event) = settled {
            append(stored(event.expect("an event")));
        }
    }
    common::plan_beside(
        &root.join("roadmap"),
        "base = 1\n\n[[release]]\ntodo = \"suzatarytwo\"\nmajor = 2\nminor = 0\n",
    );
}

fn an_instance(root: &Path) -> PathBuf {
    let path = root.join("instance.toml");
    std::fs::write(
        &path,
        format!(
            r#"
repo = "{repo}"

[signatures]
root = "{key}"

[[chains]]
name = "life"
events = "events"
untrusted = ["triage"]
actors = ["assistant", "ada", "triage"]
owner = "ada"

[[chains]]
name = "roadmap"
events = "roadmap"
untrusted = ["triage"]
actors = ["assistant", "ada", "triage"]
owner = "ada"

[[chains]]
name = "ops"
events = "events-ops"
untrusted = ["triage"]
actors = ["assistant", "ada", "triage"]
owner = "ada"

[upkeep]
chain = "ops"

[web]
viewers = ["someone@example.com"]
app_url = "https://example.invalid"

[web.act_as]
"someone@example.com" = "ada"

[web.serving]
host = "127.0.0.1"
port = 8790
tls_dir = "tls"
dist = "dist"
briefings = "briefings"

[categories]
project = 0
other = 1

[mail]
root = "mail"
state = "state.json"
notmuch = "notmuch"
mbsyncrc = "mbsyncrc"
heartbeat = "triage-heartbeat"

[[mail.accounts]]
email = "someone@example.com"
subdir = "someone"
sync = "gmail"
"#,
            repo = root.display(),
            key = suzatary_connect::cast::keys::root().as_str(),
        ),
    )
    .expect("an instance file");
    path
}

/// A checkout at 1.3.0 with one entry unreleased.
fn a_checkout(root: &Path) -> PathBuf {
    let tree = root.join("tree");
    std::fs::create_dir_all(tree.join("app")).expect("a tree");
    std::fs::write(tree.join("app/release.toml"), "version = \"1.3.0\"\n").expect("a release");
    std::fs::write(
        tree.join("CHANGELOG.md"),
        "# Changelog\n\n## [Unreleased]\n\n## [1.3.0] - 2026-09-01\n\n### Added\n- the first\n",
    )
    .expect("a changelog");
    std::fs::create_dir_all(tree.join("changelog.d")).expect("the fragments");
    std::fs::write(tree.join("changelog.d/b-fix.md"), "### Fixed\n- a fix\n").expect("a fragment");
    std::fs::write(
        tree.join("changelog.d/a-links.md"),
        "### Added\n- a calendar link\n",
    )
    .expect("a fragment");
    tree
}

fn suzatary(instance: &Path, args: &[&str]) -> std::process::Output {
    crate::binary::keyed()
        .args(["--instance", &instance.to_string_lossy()])
        .args(args)
        .output()
        .expect("the binary runs")
}

fn ok(out: &std::process::Output) -> serde_json::Value {
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("JSON on stdout")
}

#[test]
fn a_release_is_cut_from_the_chain_and_checked_against_it() {
    let root = common::scratch("release-cut");
    a_project_chain(&root);
    let instance = an_instance(&root);
    let tree = a_checkout(&root);
    let tree_arg = tree.to_string_lossy().into_owned();
    let store = roadmap(&root);
    let check = || {
        ok(&suzatary(
            &instance,
            &["release", "check", "--tree", &tree_arg, "--store", &store],
        ))
    };

    let read = ok(&suzatary(&instance, &["release", "read", "--json"]));
    assert_eq!(read["reads"], "1.0", "no release is completed");
    assert_eq!(read["releases"][0]["todo"], "suzatarytwo");
    assert_eq!(read["releases"][0]["version"], "2.0");
    assert_eq!(read["releases"][0]["place"], "next");

    let cut = ok(&suzatary(
        &instance,
        &[
            "release",
            "cut",
            "--completes",
            "suzatarytwo",
            "--completes",
            "calendarlinks",
            "--tree",
            &tree_arg,
            "--store",
            &store,
        ],
    ));
    assert_eq!(cut["version"], "2.0.0");
    assert_eq!(cut["completes"][1]["title"], "the calendarlinks item");
    let changelog = std::fs::read_to_string(tree.join("CHANGELOG.md")).expect("a changelog");
    assert!(
        changelog.contains(
            "## [Unreleased]\n\n## [2.0.0] - 20"
        ) && changelog.contains(
            "\n- Completes `calendarlinks`: the calendarlinks item\n\n### Added\n- a calendar link\n\n### Fixed\n- a fix\n"
        ),
        "{changelog}"
    );
    assert!(
        std::fs::read_dir(tree.join("changelog.d"))
            .expect("the directory")
            .next()
            .is_none(),
        "the cut removes what it folded"
    );
    let released =
        std::fs::read_to_string(tree.join("app/release.toml")).expect("the release file");
    assert!(
        released.contains("version = \"2.0.0\"\n")
            && released.contains("completes = [\"suzatarytwo\", \"calendarlinks\"]")
            && !released.contains("the calendarlinks item"),
        "{released}"
    );

    // Land checks before it records: the chain with the tree's completions done reads 2.0.
    assert_eq!(check()["version"], "2.0.0");

    ok_status(&suzatary(
        &instance,
        &[
            "todo",
            "--chain",
            "roadmap",
            "done",
            "suzatarytwo",
            "--actor",
            "assistant",
            "--note",
            "PR #7",
        ],
    ));
    assert_eq!(check()["version"], "2.0.0");

    // The next train completes no release: the next patch after the last release, which the
    // train reads off origin's newest `Release:` trailer.
    let again = ok(&suzatary(
        &instance,
        &[
            "release", "cut", "--last", "2.0.0", "--tree", &tree_arg, "--store", &store,
        ],
    ));
    assert_eq!(again["version"], "2.0.1");
}

#[test]
fn a_cut_names_only_todos_the_chain_holds() {
    let root = common::scratch("release-unknown");
    a_project_chain(&root);
    let instance = an_instance(&root);
    let tree = a_checkout(&root);
    let out = suzatary(
        &instance,
        &[
            "release",
            "cut",
            "--completes",
            "nosuchtodo",
            "--tree",
            &tree.to_string_lossy(),
            "--store",
            &roadmap(&root),
        ],
    );
    assert!(!out.status.success(), "an unknown todo was cut");
    let released = std::fs::read_to_string(tree.join("app/release.toml")).expect("a release");
    assert!(released.contains("1.3.0"), "a refused cut wrote the tree");
}

/// A checkout ahead of the chain is refused: a version never goes down.
#[test]
fn a_cut_below_the_tree_is_refused() {
    let root = common::scratch("release-behind");
    a_project_chain(&root);
    let instance = an_instance(&root);
    let tree = a_checkout(&root);
    std::fs::write(tree.join("app/release.toml"), "version = \"1.9.0\"\n").expect("a release");
    let out = suzatary(
        &instance,
        &[
            "release",
            "cut",
            "--last",
            "1.9.0",
            "--tree",
            &tree.to_string_lossy(),
            "--store",
            &roadmap(&root),
        ],
    );
    assert!(!out.status.success(), "the version went down");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("never goes down"),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn ok_status(out: &std::process::Output) {
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// `known` says where each todo is found, the roadmap before the upkeep chain, and names every
/// todo found in neither: what a train asks of one PR's `Completes:` line.
#[test]
fn known_says_where_each_todo_is_found() {
    let root = common::scratch("release-known");
    a_project_chain(&root);
    let instance = an_instance(&root);
    let store = roadmap(&root);
    let found = suzatary(
        &instance,
        &[
            "release",
            "known",
            "--store",
            &store,
            "calendarlinks",
            "opsonly",
        ],
    );
    ok_status(&found);
    assert_eq!(
        String::from_utf8_lossy(&found.stdout),
        "roadmap calendarlinks\nupkeep opsonly\n"
    );
    let out = suzatary(
        &instance,
        &[
            "release",
            "known",
            "--store",
            &store,
            "calendarlinks",
            "nosuch",
            "Bad Id",
        ],
    );
    assert!(!out.status.success());
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("nosuch") && said.contains("Bad Id"), "{said}");
}

/// A checkout whose version no tag names is cut from the tag: the hand-set number does not
/// block the count, and its section joins the release.
#[test]
fn a_cut_from_the_tag_folds_an_untagged_version() {
    let root = common::scratch("release-untagged");
    a_project_chain(&root);
    let instance = an_instance(&root);
    let tree = a_checkout(&root);
    std::fs::write(tree.join("app/release.toml"), "version = \"1.9.0\"\n").expect("a release");
    std::fs::write(
        tree.join("CHANGELOG.md"),
        "# Changelog\n\n## [Unreleased]\n\n## [1.9.0] - 2026-10-12\n\n- hand-set\n\n## [0.17.0] - 2026-09-29\n\n- old\n",
    )
    .expect("a changelog");
    let cut = ok(&suzatary(
        &instance,
        &[
            "release",
            "cut",
            "--last",
            "0.17.0",
            "--tree",
            &tree.to_string_lossy(),
            "--store",
            &roadmap(&root),
        ],
    ));
    assert_eq!(cut["version"], "1.0.0");
    let changelog = std::fs::read_to_string(tree.join("CHANGELOG.md")).expect("a changelog");
    assert!(!changelog.contains("## [1.9.0]"), "{changelog}");
    assert!(changelog.contains("## [1.0.0] - "), "{changelog}");
    assert!(changelog.contains("- hand-set"), "{changelog}");
}

/// A release completed by hand since the cut is the next train's: the chain reads above the
/// cut and the check passes, while a tree that claims more than the chain holds is refused.
#[test]
fn a_check_wants_the_chain_at_least_at_the_cut() {
    let root = common::scratch("release-at-least");
    a_project_chain(&root);
    let instance = an_instance(&root);
    let tree = a_checkout(&root);
    let tree_arg = tree.to_string_lossy().into_owned();
    ok(&suzatary(
        &instance,
        &[
            "release",
            "cut",
            "--completes",
            "calendarlinks",
            "--tree",
            &tree_arg,
            "--store",
            &roadmap(&root),
        ],
    ));
    ok_status(&suzatary(
        &instance,
        &[
            "todo",
            "--chain",
            "roadmap",
            "done",
            "suzatarytwo",
            "--actor",
            "ada",
        ],
    ));
    let above = ok(&suzatary(
        &instance,
        &[
            "release",
            "check",
            "--tree",
            &tree_arg,
            "--store",
            &roadmap(&root),
        ],
    ));
    assert_eq!(above["version"], "1.0.0", "the tag is the cut");

    std::fs::write(tree.join("app/release.toml"), "version = \"2.1.0\"\n").expect("a release");
    let below = suzatary(
        &instance,
        &[
            "release",
            "check",
            "--tree",
            &tree_arg,
            "--store",
            &roadmap(&root),
        ],
    );
    assert!(!below.status.success(), "a tree above the chain passed");
    assert!(
        String::from_utf8_lossy(&below.stderr).contains("below the tree's 2.1.0"),
        "stderr: {}",
        String::from_utf8_lossy(&below.stderr)
    );
}

/// `release items` attaches and detaches a release's todos in one trusted revision; a detached
/// item reads as dropped.
#[test]
fn items_rescope_a_release() {
    let root = common::scratch("release-items");
    a_project_chain(&root);
    let instance = an_instance(&root);
    let rescoped = ok(&suzatary(
        &instance,
        &[
            "release",
            "items",
            "suzatarytwo",
            "--remove",
            "wireonce",
            "--remove",
            "portsuites",
            "--actor",
            "ada",
        ],
    ));
    let named = |items: &serde_json::Value, todo: &str| {
        items
            .as_array()
            .and_then(|items| items.iter().find(|i| i["todo"] == todo))
            .map(|i| i["named"].clone())
    };
    assert_eq!(
        named(&rescoped["items"], "wireonce"),
        Some(serde_json::json!("dropped"))
    );
    assert_eq!(
        named(&rescoped["items"], "typedverbs"),
        Some(serde_json::json!("current"))
    );

    let back = ok(&suzatary(
        &instance,
        &[
            "release",
            "items",
            "suzatarytwo",
            "--add",
            "portsuites",
            "--actor",
            "ada",
        ],
    ));
    assert_eq!(
        named(&back["items"], "portsuites"),
        Some(serde_json::json!("current"))
    );

    for refused in [
        &["release", "items", "suzatarytwo", "--add", "nosuchtodo"][..],
        &["release", "items", "portsuites", "--add", "calendarlinks"][..],
        &["release", "items", "suzatarytwo", "--remove", "wireonce"][..],
        &["release", "items", "suzatarytwo"][..],
    ] {
        assert!(
            !suzatary(&instance, refused).status.success(),
            "{refused:?}"
        );
    }
}

/// An unknown todo exits 3, so a train skips the PR; any other failure exits 1, so it stops.
#[test]
fn known_tells_an_unknown_todo_from_a_failure() {
    let root = common::scratch("release-known-codes");
    a_project_chain(&root);
    let instance = an_instance(&root);
    let unknown = suzatary(
        &instance,
        &["release", "known", "--store", &roadmap(&root), "nosuchtodo"],
    );
    assert_eq!(unknown.status.code(), Some(3));
    let broken = suzatary(
        &instance,
        &[
            "release",
            "known",
            "--store",
            "/nonexistent",
            "calendarlinks",
        ],
    );
    assert_eq!(broken.status.code(), Some(1));
}

/// `release complete` writes each todo done once where it is found, the roadmap's with the
/// release alone as its note and the upkeep chain's with the pull request's.
#[test]
fn complete_writes_where_each_todo_is_found_once() {
    let root = common::scratch("release-complete");
    a_project_chain(&root);
    let instance = an_instance(&root);
    let first = ok(&suzatary(
        &instance,
        &[
            "release",
            "complete",
            "--release",
            "2.0.0",
            "calendarlinks",
            "wireonce",
            "opsonly",
            "--note",
            "calendarlinks=PR #7",
            "--note",
            "opsonly=PR #7",
        ],
    ));
    assert_eq!(
        first,
        serde_json::json!({"roadmap": ["calendarlinks"], "upkeep": ["opsonly"]}),
        "wireonce was done already"
    );
    let again = ok(&suzatary(
        &instance,
        &[
            "release",
            "complete",
            "--release",
            "2.0.0",
            "calendarlinks",
            "opsonly",
        ],
    ));
    assert_eq!(again, serde_json::json!({"roadmap": [], "upkeep": []}));
    let refused = suzatary(
        &instance,
        &[
            "release",
            "complete",
            "--release",
            "2.0.0",
            "portsuites",
            "nosuch",
        ],
    );
    assert!(
        !refused.status.success(),
        "a todo found nowhere was written"
    );
    let notes = |dir: &str, todo: &str| -> Vec<String> {
        suzatary_record::record::open(root.join(dir), prodrome_data::policy::Untrusted::none())
            .events()
            .expect("the store reads")
            .iter()
            .filter_map(
                |e| match <ChainEvent as prodrome_reading::sides::Sided>::on_side(e) {
                    Some(TodoEvent::Completed(done)) if done.todo.as_str() == todo => {
                        Some(done.note.clone())
                    }
                    _ => None,
                },
            )
            .collect()
    };
    assert_eq!(
        notes("roadmap", "calendarlinks"),
        vec!["the release 2.0.0".to_owned()],
        "a public store's note names nothing of the private repository"
    );
    assert_eq!(notes("events-ops", "opsonly"), vec!["PR #7".to_owned()]);
    assert!(
        notes("roadmap", "portsuites").is_empty(),
        "the refused call wrote nothing"
    );
}

/// The binary copied into the layout the flake's package installs, `<out>/bin/suzatary` beside
/// `<out>/share/suzatary/release.toml` holding `release` (none when `None`): what `--version`
/// then prints.
fn version_installed(name: &str, release: Option<&str>) -> String {
    let out = crate::common::scratch(&format!("installed-{name}"));
    std::fs::create_dir_all(out.join("bin")).expect("a bin dir");
    let exe = out.join("bin/suzatary");
    suzatary_testkit::copy_program(Path::new(&crate::binary::path()), &exe);
    if let Some(text) = release {
        let file = out.join(suzatary_cli::stamp::BESIDE);
        std::fs::create_dir_all(file.parent().expect("a share dir")).expect("a share dir");
        std::fs::write(&file, text).expect("the release file");
    }
    let ran = crate::binary::run(&exe)
        .arg("--version")
        .output()
        .expect("the copy runs");
    assert!(ran.status.success(), "{ran:?}");
    String::from_utf8(ran.stdout).expect("utf-8")
}

/// A release is data installed beside the binary, not compiled into it: one binary, copied into
/// two packages with two release files, prints each package's release, and with none `dev`.
#[test]
fn the_release_is_read_from_the_file_beside_the_binary() {
    assert_eq!(
        version_installed("one", Some("version = \"3.1.4\"\n")),
        "suzatary 3.1.4\n"
    );
    assert_eq!(
        version_installed(
            "two",
            Some("version = \"3.2.0\"\ncompletes = [\"example\"]\n")
        ),
        "suzatary 3.2.0\n"
    );
    assert_eq!(version_installed("none", None), "suzatary dev\n");
    assert!(
        version_installed("bad", Some("version = \"not one\"\n"))
            .starts_with("suzatary unreadable"),
        "a release file that holds no release is named, never read as dev"
    );
}

/// `release dry-cut`, the merge gate's `changelog` step, reads the tree as a cut does, with no
/// instance or chain, and refuses what the cut refuses, naming the file; it also wants the
/// release file's version to be the changelog's newest.
#[test]
fn a_dry_cut_reads_the_tree_as_a_cut_reads_it() {
    let root = common::scratch("release-dry-cut");
    let tree = a_checkout(&root);
    let tree_arg = tree.to_string_lossy().into_owned();
    let nowhere = root.join("no-instance.toml");
    let dry = || suzatary(&nowhere, &["release", "dry-cut", "--tree", &tree_arg]);
    let read = dry();
    assert!(
        read.status.success(),
        "{}",
        String::from_utf8_lossy(&read.stderr)
    );
    assert!(
        String::from_utf8_lossy(&read.stdout).contains("closes at 1.3.0, and 2 fragment(s)"),
        "{}",
        String::from_utf8_lossy(&read.stdout)
    );
    std::fs::write(tree.join("app/release.toml"), "version = \"1.4.0\"\n").expect("a release");
    let ahead = dry();
    let said = String::from_utf8_lossy(&ahead.stderr);
    assert!(
        !ahead.status.success() && said.contains("declares 1.4.0"),
        "{said}"
    );
    std::fs::write(tree.join("app/release.toml"), "version = \"1.3.0\"\n").expect("a release");

    std::fs::write(tree.join("changelog.d/c-bare.md"), "- under no kind\n").expect("a fragment");
    let refused = dry();
    let said = String::from_utf8_lossy(&refused.stderr);
    assert!(
        !refused.status.success() && said.contains("c-bare.md"),
        "{said}"
    );
    a_project_chain(&root);
    let instance = an_instance(&root);
    let cut = suzatary(
        &instance,
        &[
            "release",
            "cut",
            "--tree",
            &tree_arg,
            "--store",
            &roadmap(&root),
        ],
    );
    let said = String::from_utf8_lossy(&cut.stderr);
    assert!(
        !cut.status.success() && said.contains("c-bare.md"),
        "the cut refuses the same fragment: {said}"
    );
}
