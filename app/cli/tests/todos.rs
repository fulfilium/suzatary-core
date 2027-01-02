//! The todo verbs through the real binary, since the open list is a printed row the briefing
//! pastes: `todos open` never shows a held batch's `decision` record as one of the owner's
//! todos (the document and the web app keep it out the same way), a staged todo stays off the
//! chain, and each write is signed by the key its actor owns.

use std::path::{Path, PathBuf};

use prodrome_data::literal::Datetime;
use prodrome_term::fpl;
use suzatary_record::record::{mk_authored, stored, todo_event};
use suzatary_store::store::Reads as _;

pub(crate) fn scratch(name: &str) -> PathBuf {
    let root = crate::common::scratch(name);
    std::fs::create_dir_all(&root).expect("a scratch root");
    root
}

fn at(day: u32) -> Datetime {
    Datetime::new(2026, 9, day, 9, 0, 0, 0).expect("a real instant")
}

pub(crate) fn a_chain(root: &Path) {
    let store = suzatary_record::record::open(
        root.join("events"),
        prodrome_data::policy::Untrusted::none(),
    );
    suzatary_store::store::append_to(
        &store,
        suzatary_record::record::GENESIS,
        stored(
            mk_authored(
                "parkingpermit",
                at(1),
                "ada",
                "todo",
                at(1),
                suzatary_record::record::MarkupSource::escaped("Renew the parking permit"),
                fpl::mk_flat(0.75).expect("a term"),
                vec!["an errand with a recoverable cost".to_owned()],
                "",
                suzatary_record::record::MarkupSource::empty(),
                None,
                Vec::new(),
                Vec::new(),
                "",
            )
            .expect("valid"),
        ),
    )
    .expect("appends");
    suzatary_store::store::append_to(
        &store,
        suzatary_record::record::GENESIS,
        stored(
            mk_authored(
                "settletriagebatchdb12e3b7onlife",
                at(1),
                "assistant",
                "decision",
                at(1),
                suzatary_record::record::MarkupSource::escaped(
                    "Settle the triage batch db12e3b7 on life",
                ),
                fpl::mk_flat(0.55).expect("a term"),
                vec!["The secretary held it for Ada.".to_owned()],
                "",
                suzatary_record::record::MarkupSource::escaped(
                    "batch:life/db12e3b7\n\nheld, standing",
                ),
                None,
                Vec::new(),
                Vec::new(),
                "",
            )
            .expect("valid"),
        ),
    )
    .expect("appends");
}

pub(crate) fn an_instance(root: &Path) -> PathBuf {
    a_signing_instance(root, &suzatary_connect::cast::keys::root())
}

pub(crate) fn a_signing_instance(root: &Path, key: &prodrome_data::sign::PublicKey) -> PathBuf {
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

[mail]
root = "mail"
state = "state.json"
notmuch = "notmuch"
mbsyncrc = "mbsyncrc"
heartbeat = "triage-heartbeat"

[[mail.accounts]]
email = "someone@example.com"
subdir = "someone"
sync = "proton"
channel = "proton"
smtp_user = "someone@example.com"
send_addresses = ["someone@example.com"]
inbox_folders = ["Inbox"]
"#,
            repo = root.display(),
            key = key.as_str(),
        ),
    )
    .expect("an instance file");
    path
}

#[test]
fn a_held_batchs_decision_never_shows_on_the_open_list() {
    let root = scratch("decision-off-the-list");
    a_chain(&root);
    let instance = an_instance(&root);

    let output = crate::binary::keyed()
        .args([
            "--instance",
            &instance.to_string_lossy(),
            "todos",
            "open",
            "--json",
        ])
        .output()
        .expect("the binary runs");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let printed: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("todos open prints JSON");
    let rows = printed["open"].as_array().expect("an array of rows");

    assert!(
        rows.iter().all(|row| row["kind"] != "decision"),
        "a decision record showed on the open list: {rows:#?}"
    );
    assert!(
        rows.iter().any(|row| row["id"] == "parkingpermit"),
        "the ordinary todo is still on the list: {rows:#?}"
    );
}

/// A declared situation is a row of the open list with its level, marked a situation, and no
/// price orders it.
#[test]
fn a_declared_situation_lists_with_its_level_and_no_price() {
    let root = scratch("situation-row");
    a_chain(&root);
    let store = suzatary_record::record::open(
        root.join("events"),
        prodrome_data::policy::Untrusted::none(),
    );
    suzatary_store::store::append_to(
        &store,
        suzatary_record::record::GENESIS,
        stored(
            mk_authored(
                "calmhome",
                at(2),
                "ada",
                "situation",
                at(2),
                suzatary_record::record::MarkupSource::escaped("The house is calm"),
                fpl::mk_flat(0.2).expect("a term"),
                vec!["The roof leaks.".to_owned()],
                "",
                suzatary_record::record::MarkupSource::empty(),
                None,
                Vec::new(),
                Vec::new(),
                "",
            )
            .expect("valid"),
        ),
    )
    .expect("appends");
    let instance = an_instance(&root);

    let output = crate::binary::keyed()
        .args([
            "--instance",
            &instance.to_string_lossy(),
            "todos",
            "open",
            "--json",
        ])
        .output()
        .expect("the binary runs");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let printed: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("todos open prints JSON");
    let row = printed["open"]
        .as_array()
        .expect("an array of rows")
        .iter()
        .find(|row| row["id"] == "calmhome")
        .expect("the situation is listed");
    assert_eq!(row["kind"], "situation");
    assert_eq!(row["composition"]["type"], "Situation");
    assert_eq!(
        row["reading"],
        serde_json::json!({"type": "Level", "level": "20.00%"})
    );
}

pub(crate) fn signing(
    instance: &Path,
    args: &[&str],
    seeds: &[(&str, String)],
) -> std::process::Output {
    // The keys come from the seeds given and nowhere else, and `secretspec` finds its provider
    // through the config under this home.
    let isolated = instance
        .parent()
        .expect("an instance in a directory")
        .join("home");
    let mut command = crate::binary::suzatary();
    command
        .args(["--instance", &instance.to_string_lossy()])
        .args(args)
        .env("HOME", &isolated)
        .env("XDG_CONFIG_HOME", isolated.join("config"));
    for (name, seed) in seeds {
        command.env(name, seed);
    }
    command.output().expect("the binary runs")
}

pub(crate) fn objects(
    root: &Path,
) -> Vec<prodrome_data::event::Envelope<suzatary_record::record::ChainEvent>> {
    suzatary_io_chains::objects::Objects::chain(suzatary_record::record::open(
        root.join("events"),
        prodrome_data::policy::Untrusted::none(),
    ))
    .objects()
    .expect("the chain reads")
    .into_iter()
    .map(|(_, object)| object)
    .collect()
}

/// A box whose secret store is locked after a reboot still reads; each write refuses, says
/// which key and what to do, and appends nothing.
#[test]
fn a_box_whose_keys_do_not_resolve_reads_and_refuses_each_write_saying_why() {
    let root = scratch("keys-missing");
    a_chain(&root);
    let key = prodrome_dag::sign::Secret::new(&"9".repeat(64)).expect("a seed");
    let instance = a_signing_instance(&root, &key.public());
    let before = objects(&root).len();

    let done = signing(&instance, &["todo", "done", "parkingpermit"], &[]);
    assert!(!done.status.success(), "a write with no key landed");
    let said = String::from_utf8_lossy(&done.stderr);
    // This instance names no secretspec.toml, so there is no store to ask: one to repair, said
    // as one, never "not set" and never "unlock".
    assert!(
        said.contains("SUZATARY_BOX_KEY") && said.contains("repair the secret store"),
        "stderr: {said}"
    );
    assert_eq!(objects(&root).len(), before, "nothing appended");

    let open = signing(&instance, &["todos", "open"], &[]);
    assert!(
        open.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&open.stderr)
    );
    assert!(String::from_utf8_lossy(&open.stdout).contains("parking permit"));
}

/// No event is signed by a key its actor does not own: the owner's write is the root's, and a
/// write recorded as the untrusted agent is the agent key's, the only actor it is registered for.
#[test]
fn each_write_is_signed_by_the_key_its_actor_owns() {
    use prodrome_data::event::Envelope;
    let root = scratch("keys-per-actor");
    a_chain(&root);
    let (own, agent) = ("9".repeat(64), "8".repeat(64));
    let public = |seed: &str| {
        prodrome_dag::sign::Secret::new(seed)
            .expect("a seed")
            .public()
    };
    let instance = a_signing_instance(&root, &public(&own));
    let seeds = [
        (suzatary_signatures::signatures::BOX_KEY, own.clone()),
        (suzatary_signatures::signatures::AGENT_KEY, agent.clone()),
    ];
    let signer_of = |todo: &str| {
        let held = objects(&root);
        let change = held
            .iter()
            .find_map(|object| match object {
                Envelope::Change(change)
                    if matches!(
                        todo_event(object),
                        Some(suzatary_record::record::TodoEvent {
                            header,
                            kind: suzatary_record::record::EventKind::Completed { .. },
                        }) if header.todo.as_str() == todo
                    ) =>
                {
                    Some(prodrome_data::event::seal_hash(&Envelope::Change(
                        change.clone(),
                    )))
                }
                _ => None,
            })
            .expect("the write");
        held.iter()
            .find_map(|object| match object {
                Envelope::Signed(signed) if signed.object == change => Some(signed.key.clone()),
                _ => None,
            })
            .expect("signed")
    };

    for (todo, actor) in [
        ("parkingpermit", "ada"),
        ("settletriagebatchdb12e3b7onlife", "triage"),
    ] {
        let done = signing(&instance, &["todo", "done", todo, "--actor", actor], &seeds);
        assert!(
            done.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&done.stderr)
        );
    }
    assert_eq!(signer_of("parkingpermit"), public(&own));
    assert_eq!(signer_of("settletriagebatchdb12e3b7onlife"), public(&agent));
}

/// The verbs declare a situation inside a component in one act and set its level with a
/// reason; a todo has no level to set.
#[test]
fn the_situation_verbs_declare_and_set_a_level() {
    let root = scratch("situation-verbs");
    a_chain(&root);
    let own = "9".repeat(64);
    let public = prodrome_dag::sign::Secret::new(&own)
        .expect("a seed")
        .public();
    let instance = a_signing_instance(&root, &public);
    let seeds = [
        (suzatary_signatures::signatures::BOX_KEY, own),
        (suzatary_signatures::signatures::AGENT_KEY, "8".repeat(64)),
    ];
    let run = |args: &[&str]| signing(&instance, args, &seeds);
    let ok = |output: std::process::Output| {
        assert!(
            output.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        output
    };
    ok(run(&[
        "todo",
        "add",
        "household",
        "--body",
        "The household",
    ]));
    let added: serde_json::Value =
        serde_json::from_slice(&ok(run(&["todo", "show", "--json", "household"])).stdout)
            .expect("JSON");
    assert_eq!(
        added["priority"]["type"], "Absent",
        "a new todo has no term"
    );
    ok(run(&[
        "todo",
        "update",
        "household",
        "--members=+parkingpermit",
        "--mean=-4",
    ]));
    ok(run(&[
        "situation",
        "add",
        "calmhome",
        "--body",
        "The house is calm",
        "--level",
        "0.8",
        "--why",
        "Nothing is pressing.",
        "--component",
        "household",
    ]));
    ok(run(&[
        "situation",
        "set",
        "calmhome",
        "0.4",
        "--why",
        "The roof leaks.",
    ]));
    let refused = run(&["situation", "set", "parkingpermit", "0.4", "--why", "No."]);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("and not a goal"));
    assert!(
        !run(&["situation", "set", "calmhome", "1.5", "--why", "No."])
            .status
            .success()
    );

    // Each level is stored as the bare `Flat(level)`, not as a price's form of it.
    let stored: Vec<_> = objects(&root)
        .iter()
        .filter_map(|object| match todo_event(object) {
            Some(suzatary_record::record::TodoEvent {
                header,
                kind: suzatary_record::record::EventKind::Authored(record),
            }) if header.todo.as_str() == "calmhome" => Some(record.spec.clone()),
            _ => None,
        })
        .collect();
    for level in [0.8, 0.4] {
        assert!(
            stored.contains(&fpl::mk_flat(level).expect("a level")),
            "{level}: {stored:?}"
        );
    }

    let listed = ok(run(&["todos", "open", "--json"]));
    let printed: serde_json::Value = serde_json::from_slice(&listed.stdout).expect("JSON");
    let row = |id: &str| {
        printed["open"]
            .as_array()
            .expect("rows")
            .iter()
            .find(|row| row["id"] == id)
            .cloned()
            .expect("listed")
    };
    assert_eq!(row("calmhome")["reading"]["level"], "40.00%");
    assert_eq!(row("calmhome")["groups"], serde_json::json!(["household"]));
}

type Lifecycle =
    fn(
        &str,
        Datetime,
        &str,
        &str,
    ) -> Result<suzatary_record::record::TodoEvent, prodrome_data::literal::ProdromeError>;

#[derive(Debug, Clone)]
enum Step {
    Authored(f64, String),
    Event(Lifecycle),
}

const IDS: [&str; 3] = ["permit", "taxes", "garden"];

fn step() -> impl proptest::strategy::Strategy<Value = (usize, &'static str, Step)> {
    use proptest::prelude::*;
    let lifecycle: [Lifecycle; 3] = [
        prodrome_todo::event::mk_completed,
        prodrome_todo::event::mk_cancelled,
        prodrome_todo::event::mk_reopened,
    ];
    let step = prop_oneof![
        (1u32..100, "[a-z]{1,12}( [a-z]{1,12}){0,3}")
            .prop_map(|(percent, body)| Step::Authored(f64::from(percent) / 100.0, body)),
        prop::sample::select(lifecycle.to_vec()).prop_map(Step::Event),
    ];
    (
        0..IDS.len(),
        prop::sample::select(vec!["ada", "assistant"]),
        step,
    )
}

/// Each reading verb's status and stdout.
fn readings(instance: &Path, store: &[&str]) -> Vec<(bool, Vec<u8>)> {
    let mut verbs = vec![vec!["todos", "open", "--json"], vec!["todos", "open"]];
    verbs.extend(IDS.iter().map(|id| vec!["todo", "show", id]));
    verbs
        .into_iter()
        .map(|verb| {
            let output = crate::binary::keyed()
                .args(["--instance", &instance.to_string_lossy()])
                .args(verb)
                .args(store)
                .output()
                .expect("the binary runs");
            (output.status.success(), output.stdout)
        })
        .collect()
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(12))]

    /// `onequery` across the two doors: a store read by its path, with no instance file, reads as
    /// the same store mounted in an instance whose policy believes every writer.
    #[test]
    fn a_store_read_by_its_path_reads_as_the_same_store_mounted(
        steps in proptest::collection::vec(step(), 0..12)
    ) {
        let root = scratch("by-path");
        let events = root.join("events");
        let store = suzatary_record::record::open(&events, prodrome_data::policy::Untrusted::none());
        for (day, (id, actor, step)) in (1..).zip(&steps) {
            let (todo, when) = (IDS[*id], at(day));
            let event = match step {
                Step::Authored(value, body) => mk_authored(
                    todo, when, actor, "todo", when,
                    suzatary_record::record::MarkupSource::escaped(body),
                    fpl::mk_flat(*value).expect("a term"),
                    vec!["generated".to_owned()], "",
                    suzatary_record::record::MarkupSource::empty(),
                    None, Vec::new(), Vec::new(), "",
                ),
                Step::Event(build) => build(todo, when, actor, ""),
            };
            suzatary_store::store::append_to(
                &store,
                suzatary_record::record::GENESIS,
                stored(event.expect("valid")),
            )
            .expect("appends");
        }
        let instance = an_instance(&root);
        let mounted = std::fs::read_to_string(&instance)
            .expect("reads")
            .replace(r#"untrusted = ["triage"]"#, "untrusted = []");
        std::fs::write(&instance, mounted).expect("writes");

        // A row names its store, `store` read by path and `life` mounted.
        let by_path: Vec<(bool, Vec<u8>)> = readings(
            &root.join("no-instance.toml"),
            &["--store", &events.to_string_lossy()],
        )
        .into_iter()
        .map(|(ok, out)| {
            let named = String::from_utf8_lossy(&out)
                .replace(r#""chain":"store""#, r#""chain":"life""#)
                .replace("store      ", "life       ");
            (ok, named.into_bytes())
        })
        .collect();
        proptest::prop_assert_eq!(&by_path, &readings(&instance, &[]));
        proptest::prop_assert!(by_path[0].0, "{}", String::from_utf8_lossy(&by_path[0].1));
    }
}

/// In a directory `prodrome init` began, git ignores the store's heads record and lock, and
/// never `flake.lock`, the lock that pins the application. Its charter, a stored format, reads
/// back as written, and a charter with anything but its one field is refused.
#[test]
fn prodrome_init_ignores_the_stores_derived_files_and_keeps_its_charter() {
    let root = scratch("prodrome-ignores");
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(args)
            .status()
            .expect("git runs")
            .success()
    };
    assert!(git(&["init", "-q"]));
    let began = crate::binary::suzatary()
        .args([
            "prodrome",
            "init",
            "--public",
            "--store",
            &root.to_string_lossy(),
        ])
        .output()
        .expect("the binary runs");
    assert!(
        began.status.success(),
        "{}",
        String::from_utf8_lossy(&began.stderr)
    );
    for derived in [".heads", ".lock"] {
        assert!(
            git(&["check-ignore", "-q", derived]),
            "{derived} is not ignored"
        );
    }
    assert!(
        !git(&["check-ignore", "-q", "flake.lock"]),
        "flake.lock is ignored"
    );

    let charter = root.join("charter.toml");
    assert_eq!(
        std::fs::read_to_string(&charter).expect("written"),
        "public = true\n"
    );
    let init = |public: &[&str]| {
        crate::binary::suzatary()
            .args(["prodrome", "init", "--store", &root.to_string_lossy()])
            .args(public)
            .status()
            .expect("the binary runs")
            .success()
    };
    assert!(init(&["--public"]), "a second run under the same charter");
    assert!(!init(&[]), "a run under another charter");
    for refused in ["public = 1\n", "public = true\nmembers = []\n"] {
        std::fs::write(&charter, refused).expect("writes");
        assert!(!init(&["--public"]), "{refused:?} read as a charter");
    }
}

/// The entries that `todo show` reaches the todo under a group with, as (ancestor, kind, words).
fn context_of(
    instance: &Path,
    seeds: &[(&str, String)],
    todo: &str,
) -> Vec<(String, String, String)> {
    let shown = signing(instance, &["todo", "show", "--json", todo], seeds);
    assert!(
        shown.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&shown.stderr)
    );
    let printed: serde_json::Value = serde_json::from_slice(&shown.stdout).expect("json");
    printed["context"]
        .as_array()
        .expect("a context")
        .iter()
        .map(|row| {
            let text = |field: &str| row[field].as_str().expect("text").to_owned();
            (text("ancestor"), text("kind"), text("words"))
        })
        .collect()
}

/// A rule recorded on a group reaches a todo under it, and a retired rule reaches none.
#[test]
fn a_note_on_a_group_reaches_the_todos_under_it_until_it_is_retired() {
    let root = scratch("entries");
    a_chain(&root);
    let own = "9".repeat(64);
    let key = prodrome_dag::sign::Secret::new(&own).expect("a seed");
    let instance = a_signing_instance(&root, &key.public());
    let seeds = [
        (suzatary_signatures::signatures::BOX_KEY, own),
        (suzatary_signatures::signatures::AGENT_KEY, "8".repeat(64)),
    ];
    let run = |args: &[&str]| {
        let done = signing(&instance, args, &seeds);
        assert!(
            done.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&done.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&done.stdout).unwrap_or_default()
    };
    run(&[
        "todo",
        "add",
        "errands",
        "--body",
        "Errands",
        "--rationale",
        "A group.",
    ]);
    run(&["todo", "update", "errands", "--members", "+parkingpermit"]);
    run(&["todo", "update", "errands", "--mean", "-4"]);
    assert!(context_of(&instance, &seeds, "parkingpermit").is_empty());

    let noted = run(&["todo", "note", "errands", "--rule", "Pay in cash."]);
    assert_eq!(
        context_of(&instance, &seeds, "parkingpermit"),
        [(
            "errands".to_owned(),
            "rule".to_owned(),
            "Pay in cash.".to_owned()
        )]
    );

    let entry = noted["entry"]
        .as_str()
        .expect("the entry's name")
        .to_owned();
    run(&["todo", "note", "errands", "--entry", &entry, "--retire"]);
    assert!(context_of(&instance, &seeds, "parkingpermit").is_empty());
}

/// A situation written straight into the chain with `spec` as its term, since the verbs only
/// write a bare level.
fn a_situation_with(root: &Path, id: &str, day: u32, spec: prodrome_term::term::Term) {
    let store = suzatary_record::record::open(
        root.join("events"),
        prodrome_data::policy::Untrusted::none(),
    );
    suzatary_store::store::append_to(
        &store,
        suzatary_record::record::GENESIS,
        stored(
            mk_authored(
                id,
                at(day),
                "ada",
                "situation",
                at(day),
                suzatary_record::record::MarkupSource::escaped("The street is quiet"),
                spec,
                vec!["Measured from the mail.".to_owned()],
                "",
                suzatary_record::record::MarkupSource::empty(),
                None,
                Vec::new(),
                Vec::new(),
                "",
            )
            .expect("valid"),
        ),
    )
    .expect("appends");
}

/// The level of `todo` on a row of the page, by the two readings of the chain set that the
/// `/api/chains/life` route calls.
fn level_on_the_page(root: &Path, todo: &str) -> Option<f64> {
    let life = suzatary_base::chains::ChainName::new("life").expect("a slug");
    let objects = objects(root)
        .into_iter()
        .map(|object| (prodrome_data::event::seal_hash(&object), object))
        .collect();
    let read = suzatary_signatures::chain_set::Read::of_objects([(
        life.clone(),
        prodrome_data::policy::Untrusted::none(),
        objects,
    )]);
    let set = read.set(Datetime::new(2100, 1, 1, 0, 0, 0, 0).expect("an instant"));
    let rows = set.entries(&life).expect("rows");
    let levels = set.levels(&life, &rows).expect("levels");
    let row = rows
        .iter()
        .find(|row| row.key.as_str() == todo)
        .expect("a row");
    levels.value(row).expect("every member is held")
}

/// A todo that reaches a level of its goal: `todo show` prints the pair, and finishing it writes
/// nothing on the goal. The goal then reads the level that was stated, and so does the group above
/// it, on the command line and on the page.
#[test]
fn a_finished_todo_raises_its_goal_with_no_event_of_the_goal() {
    let root = scratch("link-journey");
    a_chain(&root);
    let own = "9".repeat(64);
    let public = prodrome_dag::sign::Secret::new(&own)
        .expect("a seed")
        .public();
    let instance = a_signing_instance(&root, &public);
    let seeds = [
        (suzatary_signatures::signatures::BOX_KEY, own),
        (suzatary_signatures::signatures::AGENT_KEY, "8".repeat(64)),
    ];
    let run = |args: &[&str]| {
        let output = signing(&instance, args, &seeds);
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).expect("text")
    };
    let of_the_goal = || {
        objects(&root)
            .iter()
            .filter_map(todo_event)
            .filter(|event| event.header.todo.as_str() == "calmhome")
            .count()
    };
    run(&[
        "situation",
        "add",
        "calmhome",
        "--body",
        "The home is calm",
        "--level",
        "0.6",
        "--why",
        "Two loud evenings a week.",
    ]);
    run(&[
        "todo",
        "add",
        "hangcurtains",
        "--body",
        "Hang the curtains",
        "--moves",
        "+calmhome=0.7",
    ]);
    assert!(run(&["todo", "show", "hangcurtains"]).contains("60 → 70%"));
    a_group_over(&root, "everything", "calmhome", 2);
    let both_read = |level: f64| {
        for todo in ["calmhome", "everything"] {
            let shown: serde_json::Value =
                serde_json::from_str(&run(&["todo", "show", "--json", todo])).expect("JSON");
            let printed = format!("{:.2}%", level * 100.0);
            let block = shown["candidates"][0]["block"].as_str().expect("a block");
            assert!(block.contains(&format!("priority: {printed}")), "{block}");
            let on_the_page = level_on_the_page(&root, todo).expect("a level");
            assert!((on_the_page - level).abs() < 1e-9, "{todo}: {on_the_page}");
        }
    };
    both_read(0.6);

    let before = of_the_goal();
    run(&["todo", "done", "hangcurtains"]);
    assert_eq!(of_the_goal(), before);
    both_read(0.7);
    let goal: serde_json::Value =
        serde_json::from_str(&run(&["todo", "show", "--json", "calmhome"])).expect("JSON");
    assert_eq!(goal["reading"]["level"], "70.00%", "{goal}");
    // A row of the list with a deadline ahead also says what the goal reads if it is missed.
    run(&[
        "todo",
        "add",
        "oilhinges",
        "--body",
        "Oil the hinges",
        "--due",
        "2099-12-27",
        "--moves",
        "+calmhome=0.8/0.4",
    ]);
    let list = run(&["todos", "open"]);
    let said = "The home is calm 70 → 80%, 40% if missed";
    assert!(list.contains(said), "{list}");
}

/// A link that replaced a todo's own price left the sentence that explained the price in its
/// record: the row is still written and shown, the sentence with it. No verb writes that state now,
/// so the record is written straight into the chain.
#[test]
fn a_rationale_with_no_price_left_is_written_and_shown() {
    let root = scratch("unpriced-rationale");
    a_chain(&root);
    let own = "9".repeat(64);
    let public = prodrome_dag::sign::Secret::new(&own)
        .expect("a seed")
        .public();
    let instance = a_signing_instance(&root, &public);
    let seeds = [
        (suzatary_signatures::signatures::BOX_KEY, own),
        (suzatary_signatures::signatures::AGENT_KEY, "8".repeat(64)),
    ];
    let run = |args: &[&str]| {
        let output = signing(&instance, args, &seeds);
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).expect("text")
    };
    let goal = ["situation", "add", "calmhome", "--body", "The home is calm"];
    run(&[
        &goal[..],
        &["--level", "0.6", "--why", "Two loud evenings a week."],
    ]
    .concat());
    a_record(
        &root,
        "hangcurtains",
        1,
        fpl::mk_absent(),
        "The goal carries it.",
    );
    run(&["todo", "update", "hangcurtains", "--moves", "+calmhome=0.7"]);
    run(&[
        "todo",
        "update",
        "hangcurtains",
        "--detail-append",
        "Bring the logbook.",
    ]);
    assert!(run(&["todo", "show", "hangcurtains"]).contains("Bring the logbook."));
    let shown: serde_json::Value =
        serde_json::from_str(&run(&["todo", "show", "--json", "hangcurtains"])).expect("JSON");
    let block = shown["candidates"][0]["block"].as_str().expect("a block");
    assert!(
        block.starts_with("// The goal carries it.\n#todo("),
        "{block}"
    );
    assert!(!block.contains("priority:"), "{block}");
}

/// A group `id` over the single member `member`, written straight into the chain on `day`.
fn a_group_over(root: &Path, id: &str, member: &str, day: u32) {
    let member = prodrome_data::event::TodoId::new(member).expect("an id");
    let group =
        prodrome_todo::group::Group::new(-4.0, vec![prodrome_todo::group::Edge::to(member)])
            .expect("a group");
    a_record(root, id, day, group.term().clone(), "The root.");
}

/// A record of `ada`'s for the todo `id`, written straight into the chain on `day`.
fn a_record(root: &Path, id: &str, day: u32, spec: prodrome_term::term::Term, rationale: &str) {
    let store = suzatary_record::record::open(
        root.join("events"),
        prodrome_data::policy::Untrusted::none(),
    );
    suzatary_store::store::append_to(
        &store,
        suzatary_record::record::GENESIS,
        stored(
            mk_authored(
                id,
                at(day),
                "ada",
                "todo",
                at(day),
                suzatary_record::record::MarkupSource::escaped(id),
                spec,
                vec![rationale.to_owned()],
                "",
                suzatary_record::record::MarkupSource::empty(),
                None,
                Vec::new(),
                Vec::new(),
                "",
            )
            .expect("valid"),
        ),
    )
    .expect("appends");
}

/// Each instant of `todos replay` holds what `todos open --json --at` prints at that instant:
/// the replay is a loop over the list and prices nothing of its own.
#[test]
fn a_replay_at_each_instant_is_the_open_list_at_that_instant() {
    let root = scratch("replay-is-the-list");
    a_chain(&root);
    a_situation_with(&root, "calmhome", 1, fpl::mk_flat(0.2).expect("a term"));
    a_group_over(&root, "everything", "calmhome", 1);
    for event in holding("parkingpermit", "calmhome", 0.2) {
        appended(&root, "events", event);
    }
    let instance = an_instance(&root);
    let run = |args: &[&str]| {
        let output = crate::binary::keyed()
            .args(["--instance", &instance.to_string_lossy()])
            .args(args)
            .output()
            .expect("the binary runs");
        assert!(
            output.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).expect("text")
    };

    let replayed = run(&[
        "todos",
        "replay",
        "--from",
        "2026-09-01T12:00:00",
        "--every",
        "1d",
        "--at",
        "2026-09-03T12:00:00",
        "--json",
    ]);
    let frames: Vec<serde_json::Value> = replayed
        .lines()
        .map(|line| serde_json::from_str(line).expect("a frame per line"))
        .collect();
    assert_eq!(frames.len(), 3);
    for frame in &frames {
        let listed: serde_json::Value = serde_json::from_str(&run(&[
            "todos",
            "open",
            "--json",
            "--at",
            frame["at"].as_str().expect("an instant"),
        ]))
        .expect("JSON");
        let ranked: Vec<serde_json::Value> = listed["open"]
            .as_array()
            .expect("rows")
            .iter()
            .map(|row| {
                serde_json::json!({
                    "chain": row["chain"], "id": row["id"], "reading": row["reading"],
                    "priority": row["priority"],
                })
            })
            .collect();
        assert_eq!(frame["open"], serde_json::Value::Array(ranked));
    }
    let last = &frames[2];
    assert!(last["stores"][0]["root"]["reading"].is_number(), "{last}");
    assert!(
        last["open"]
            .as_array()
            .expect("rows")
            .iter()
            .any(|row| row["id"] == "parkingpermit" && row["reading"]["type"] == "Priced"),
        "{last}"
    );
}

/// Appends `event` to the chain kept in `events` under `root`.
pub(crate) fn appended(root: &Path, events: &str, event: suzatary_record::record::TodoEvent) {
    let store =
        suzatary_record::record::open(root.join(events), prodrome_data::policy::Untrusted::none());
    suzatary_store::store::append_to(&store, suzatary_record::record::GENESIS, stored(event))
        .expect("appends");
}

pub(crate) fn a_plain(
    id: &str,
    kind: &str,
    spec: prodrome_term::term::Term,
) -> suzatary_record::record::TodoEvent {
    mk_authored(
        id,
        at(1),
        "ada",
        kind,
        at(1),
        suzatary_record::record::MarkupSource::escaped(id),
        spec,
        vec!["Because.".to_owned()],
        "",
        suzatary_record::record::MarkupSource::empty(),
        None,
        Vec::new(),
        Vec::new(),
        "",
    )
    .expect("valid")
}

fn a_group_of(
    id: &str,
    edges: Vec<prodrome_todo::group::Edge>,
) -> suzatary_record::record::TodoEvent {
    let group = prodrome_todo::group::Group::new(-4.0, edges).expect("a group");
    a_plain(id, "todo", group.term().clone())
}

/// `situation` seen at `level` while `todo`, with nothing of it done, leaves a tenth of it.
pub(crate) fn holding(
    todo: &str,
    situation: &str,
    level: f64,
) -> [suzatary_record::record::TodoEvent; 2] {
    use prodrome_todo::event::{Left, Over, mk_cost_revised, mk_goal_read};
    let left = Left::new(0.1).expect("a part");
    let over = Over::new([(id(todo), left)].into()).expect("one todo");
    let seen = fpl::mk_flat(level).expect("a term");
    [
        mk_cost_revised(todo, at(2), "ada", id(situation), left, "moves").expect("a cost"),
        mk_goal_read(situation, at(2), "ada", seen, over, "moves").expect("a reading"),
    ]
}

/// A box whose `life` and `work` each hold a root over a situation and an action that moves it,
/// and whose `total` holds one group over both roots.
fn a_box_with_a_total(name: &str) -> PathBuf {
    use prodrome_todo::group::{Edge, Referent};
    use std::fmt::Write as _;
    let root = scratch(name);
    a_chain(&root);
    appended(
        &root,
        "events",
        a_plain("calmhome", "situation", fpl::mk_flat(0.2).expect("a term")),
    );
    appended(
        &root,
        "events",
        a_group_of("everything", vec![Edge::to(id("calmhome"))]),
    );
    for event in holding("parkingpermit", "calmhome", 0.2) {
        appended(&root, "events", event);
    }
    appended(
        &root,
        "events-work",
        a_plain("shipped", "situation", fpl::mk_flat(0.4).expect("a term")),
    );
    appended(
        &root,
        "events-work",
        a_group_of("workroot", vec![Edge::to(id("shipped"))]),
    );
    appended(
        &root,
        "events-work",
        a_plain("deploy", "todo", fpl::mk_absent()),
    );
    for event in holding("deploy", "shipped", 0.4) {
        appended(&root, "events-work", event);
    }
    let named = |store: &str, todo: &str| Edge {
        member: Referent::In {
            store: id(store),
            todo: id(todo),
        },
        weight: 1.0,
        offset: 0.0,
    };
    appended(
        &root,
        "events-total",
        a_group_of(
            "total",
            vec![named("life", "everything"), named("work", "workroot")],
        ),
    );
    let instance = an_instance(&root);
    let text = std::fs::read_to_string(&instance).expect("the instance");
    let mut chains = text;
    for chain in ["work", "total"] {
        write!(
            chains,
            "\n[[chains]]\nname = \"{chain}\"\nevents = \"events-{chain}\"\nuntrusted = []\n\
             actors = [\"ada\"]\nowner = \"ada\"\n"
        )
        .expect("writes");
    }
    std::fs::write(&instance, chains).expect("the instance");
    instance
}

/// `todos open --objective` prices the actions of every store under one total that names the
/// roots of two stores, and each row also shows its price under its own store's root. Under the
/// root of one store alone, the other store's rows read outside this objective.
#[test]
fn two_stores_are_listed_under_a_total_and_each_row_shows_its_own_root() {
    let instance = a_box_with_a_total("objective-two-stores");
    let run = |args: &[&str]| {
        let output = crate::binary::keyed()
            .args(["--instance", &instance.to_string_lossy()])
            .args(["todos", "open", "--json"])
            .args(args)
            .output()
            .expect("the binary runs");
        (
            output.status.success(),
            String::from_utf8(output.stdout).expect("text"),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    };
    let reading = |json: &str, todo: &str, field: &str| -> serde_json::Value {
        let list: serde_json::Value = serde_json::from_str(json).expect("JSON");
        list["open"]
            .as_array()
            .expect("rows")
            .iter()
            .find(|row| row["id"] == todo)
            .unwrap_or_else(|| panic!("{todo} in {list}"))[field]
            .clone()
    };

    let (ok, total, why) = run(&["--objective", "todo:total/total"]);
    assert!(ok, "{why}");
    for todo in ["parkingpermit", "deploy"] {
        assert_eq!(
            reading(&total, todo, "reading")["type"],
            "Priced",
            "{todo}: {total}"
        );
        assert_eq!(
            reading(&total, todo, "own_root")["type"],
            "Priced",
            "{todo}"
        );
    }
    let (ok, one, why) = run(&["--objective", "todo:work/workroot"]);
    assert!(ok, "{why}");
    assert_eq!(reading(&one, "deploy", "reading")["type"], "Priced");
    assert_eq!(reading(&one, "parkingpermit", "reading")["type"], "Outside");
    assert_eq!(reading(&one, "parkingpermit", "own_root")["type"], "Priced");

    let (ok, _, why) = run(&["--objective", "todo:nowhere/total"]);
    assert!(
        !ok && why.contains("no store this deployment holds"),
        "{why}"
    );
}

fn id(name: &str) -> prodrome_data::event::TodoId {
    prodrome_data::event::TodoId::new(name).expect("an id")
}

/// `todos gaps` reads the plan that prices the open list: of three situations under one root, the
/// low one that no action moves comes first with no cover, the low one that an action moves
/// follows with all its cover, and the high one that nothing needs comes last.
#[test]
fn gaps_list_the_unmoved_low_situation_first_from_the_plan_the_prices_read() {
    use prodrome_todo::group::Edge;
    let root = scratch("gaps-three-situations");
    a_chain(&root);
    for (name, level) in [("quietstreet", 0.1), ("calmhome", 0.1), ("goodhealth", 0.9)] {
        appended(
            &root,
            "events",
            a_plain(name, "situation", fpl::mk_flat(level).expect("a term")),
        );
    }
    appended(
        &root,
        "events",
        a_group_of(
            "everything",
            ["quietstreet", "calmhome", "goodhealth"]
                .map(|name| Edge::to(id(name)))
                .to_vec(),
        ),
    );
    for event in holding("parkingpermit", "calmhome", 0.1) {
        appended(&root, "events", event);
    }
    let instance = an_instance(&root);
    let run = |verb: &[&str]| {
        let output = crate::binary::keyed()
            .args(["--instance", &instance.to_string_lossy(), "todos"])
            .args(verb)
            .output()
            .expect("the binary runs");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).expect("text")
    };
    let gaps = run(&["gaps"]);
    let lines: Vec<Vec<&str>> = gaps.lines().map(|line| line.split(' ').collect()).collect();
    let names: Vec<&str> = lines.iter().map(|line| line[1]).collect();
    assert_eq!(names, ["quietstreet", "calmhome", "goodhealth"], "{gaps}");
    assert_eq!(lines[0][3], "0.00", "{gaps}");
    assert_eq!(lines[1][3], "1.00", "{gaps}");
    assert_eq!(lines[0][2], lines[1][2], "{gaps}");
    assert!(
        !run(&["open"]).contains("pull"),
        "a gap is no row of the open list"
    );
    let own = run(&["gaps", "--chain", "life"]);
    assert_eq!(own, gaps);
}
