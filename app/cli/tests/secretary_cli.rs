//! The operator's `suzatary secretary` verbs over a real `Instance` (`suzatary init`'s own
//! output), answering proposals made by a round of the scripted model over the served app.

use crate::common;

use std::sync::Arc;

use clap::Parser;
use suzatary_base::conversation_id::ConversationId;
use suzatary_cli::commands::init;
use suzatary_cli::instance::Instance;
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::responded::Responded;
use suzatary_lines::secretary::conversations;
use suzatary_lines::secretary::transcript;

/// Builds [`init::Args`] through `clap`'s own parser, as `tests/init.rs` does.
#[derive(Debug, Parser)]
struct Wrapper {
    #[command(flatten)]
    args: init::Args,
}

fn parse(argv: &[&str]) -> init::Args {
    let mut full = vec!["suzatary-secretary-cli-test"];
    full.extend_from_slice(argv);
    Wrapper::parse_from(full).args
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = crate::common::scratch(name);
    std::fs::create_dir_all(&dir).expect("a temp dir");
    dir
}

/// A fresh `Instance` over a temp directory: `ada` and the agents on every roster.
pub(crate) fn fresh_instance(name: &str) -> Instance {
    let dir = temp_dir(name);
    let instance_path = dir.join("instance.toml");
    let repo = dir.to_str().expect("a utf-8 temp path");
    let args = parse(&[
        "--name",
        "Ada",
        "--city",
        "London",
        "--zone",
        "Europe/London",
        "--box",
        "ada-box.tailnet.ts.net",
        "--login",
        "her@example.test",
        "--repo",
        repo,
    ]);
    init::run_keyed(&instance_path, args, &env_beside(&instance_path), |_| {
        Ok(suzatary_signatures::signatures::BoxKeys::of(
            &suzatary_connect::cast::keys::root(),
            &suzatary_base::capability::Secret::new(suzatary_connect::cast::keys::ROOT),
            &suzatary_base::capability::Secret::new(suzatary_connect::cast::keys::AGENT),
        )?)
    })
    .expect("a fresh init");
    Instance::read(&instance_path, &env_beside(&instance_path)).expect("it reads back")
}

/// A round of the scripted model over the served app proposing one email in `instance`'s stores.
fn proposed(instance: &Instance) -> ConversationId {
    let first = instance.chains.first();
    let chain = suzatary_io_chains::objects::Objects::chain(suzatary_record::record::open(
        first.events.clone(),
        first.policy.untrusted.clone(),
    ));
    let ada = common::login("ada@example.test");
    let fakes = common::Fakes::over(instance.data().to_path_buf(), chain)
        .whois(common::FakeWhois::new().naming(common::v4(), ada.clone()))
        .model(common::FakeModel::saying([
            r#"{"say": "Here is the reply.",
                "calls": [{"verb": "propose_email", "args": {
                  "account": "her@example.test", "to": "counsel@example.test",
                  "subject": "The reply", "body": "Here it is.",
                  "why": "Counsel asked for it and the last scan is done.",
                  "sources": "mail:a1b2c3d4e5f6"}}]}"#,
            r#"{"say": "Proposed."}"#,
        ]));
    let deployment = common::deployment([ada.clone()], [(ada, common::actor("ada"))]);
    let base = common::Server::new(Arc::new(fakes), deployment, Vec::new())
        .start()
        .base;
    let id = common::opened(&base, "Morning");
    let _ = common::say(&base, &id, "draft the reply to counsel");
    common::poll_conversation(&base, &id, |payload| {
        payload["state"] == "idle"
            && payload["proposals"]
                .as_array()
                .is_some_and(|p| !p.is_empty())
    });
    ConversationId::new(id).expect("the id the box minted")
}

/// A `Cancelled` with the owner's reason and one act turn; a second dismissal writes nothing.
#[test]
fn the_cli_dismiss_cancels_the_proposal_the_route_would() {
    let instance = fresh_instance("dismiss");
    let id = proposed(&instance);
    let conversations = instance.conversation_stores();
    let inbox = suzatary_io_chains::objects::Objects::open(instance.secretary.inbox.clone());
    let dismiss = || {
        suzatary_cli::commands::secretary::dismiss(
            &instance,
            id.as_str(),
            0,
            "wrong person, this goes to Mira",
            None,
        )
        .expect("the dismissal runs");
    };

    dismiss();
    let stored = conversations::read(conversations.conversations(), &id).expect("it reads");
    let fold = inbox::fold(&inbox).expect("the inbox reads");
    let standing = stored.standing(0, &fold).expect("proposal 0");
    assert!(
        matches!(
            standing.object.reading.shown().map(|answer| &answer.response),
            Some(Responded::Dismissed { reason }) if reason == "wrong person, this goes to Mira"
        ),
        "{standing:?}"
    );
    let turns = stored.turns.len();

    dismiss();
    let again = conversations::read(conversations.conversations(), &id).expect("it reads");
    assert_eq!(
        again.turns.len(),
        turns,
        "a second dismissal writes nothing"
    );
    let fold = inbox::fold(&inbox).expect("the inbox reads");
    assert_eq!(
        again
            .standing(0, &fold)
            .expect("proposal 0")
            .object
            .responses
            .len(),
        1
    );
}

fn verify(instance: &Instance) -> std::process::Output {
    crate::binary::keyed()
        .args([
            "--instance",
            &instance.data().join("instance.toml").to_string_lossy(),
            "verify",
        ])
        .output()
        .expect("the binary runs")
}

/// Every prodrome but the cache tier's, and a damaged conversation object is a failure, never
/// silence.
#[test]
fn verify_walks_every_store() {
    let instance = fresh_instance("verify");
    proposed(&instance);

    let clean = verify(&instance);
    let said = String::from_utf8_lossy(&clean.stdout);
    assert!(clean.status.success(), "{said}");
    let mut wanted: Vec<String> = instance
        .chains
        .iter()
        .map(|chain| {
            format!(
                "{} chain OK — {}",
                chain.policy.name,
                chain.events.display()
            )
        })
        .collect();
    wanted.push(format!("inbox OK — {}", instance.secretary.inbox.display()));
    wanted.push(format!(
        "lines OK — {}",
        instance.secretary.line_store().display()
    ));
    wanted.push(format!(
        "memory OK — {}",
        instance.secretary.memory.display()
    ));
    wanted.push(format!(
        "digests OK — {}",
        instance.secretary.digests.display()
    ));
    wanted.push(format!("decisions OK — {}", instance.decisions().display()));
    wanted.push(format!(
        "topics OK — {}",
        instance.secretary.topics.memberships.display()
    ));
    wanted.push(format!(
        "topic-aliases OK — {}",
        instance.secretary.topics.aliases.display()
    ));
    wanted.push(format!("asks OK — {}", instance.asks().display()));
    wanted.push(format!("requests OK — {}", instance.requests().display()));
    assert_eq!(said.lines().collect::<Vec<_>>(), wanted);

    let object = std::fs::read_dir(instance.secretary.line_store().join("objects"))
        .expect("the conversations hold objects")
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "py"))
        .expect("an object");
    let mut bytes = std::fs::read(&object).expect("an object reads");
    bytes.extend_from_slice(b"# tampered\n");
    std::fs::write(&object, bytes).expect("an object writes");

    let damaged = verify(&instance);
    assert!(
        !damaged.status.success(),
        "a damaged conversation fails verify"
    );
    let said = String::from_utf8_lossy(&damaged.stdout);
    assert!(!said.contains("lines OK"), "{said}");
    let complained = String::from_utf8_lossy(&damaged.stderr);
    assert!(
        complained.lines().any(|line| line.starts_with("lines: ")),
        "{complained}"
    );
}

#[test]
fn show_and_verify_name_a_proposal_line_the_inbox_does_not_hold() {
    let instance = fresh_instance("unplaced");
    let id = proposed(&instance);
    // The inbox as a replica would hold it before the proposal's record arrived: empty.
    std::fs::remove_dir_all(&instance.secretary.inbox).expect("the inbox removes");
    std::fs::create_dir_all(&instance.secretary.inbox).expect("an empty inbox");

    let shown = crate::binary::keyed()
        .args([
            "--instance",
            &instance.data().join("instance.toml").to_string_lossy(),
            "secretary",
            "show",
            id.as_str(),
        ])
        .output()
        .expect("the binary runs");
    let said = String::from_utf8_lossy(&shown.stdout);
    assert!(
        shown.status.success(),
        "{said}{}",
        String::from_utf8_lossy(&shown.stderr)
    );
    assert!(
        said.contains("PROPOSAL 0 [UNPLACED — the inbox holds no record of it]"),
        "{said}"
    );

    let verified = verify(&instance);
    assert!(!verified.status.success(), "an unplaced line fails verify");
    let complained = String::from_utf8_lossy(&verified.stderr);
    assert!(
        complained.lines().any(|line| line
            == format!("lines: proposal:{id}/0 has no card: the inbox holds no record of it")),
        "{complained}"
    );
}

/// The push rests on `verify` alone, so a store it stages and nothing checks is one a damaged
/// object could reach the remote through.
#[test]
fn every_directory_the_push_stages_is_a_store_verify_reads() {
    let instance = fresh_instance("verify-staged");
    let out = verify(&instance);
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{said}");
    let read: Vec<std::path::PathBuf> = said
        .lines()
        .filter_map(|line| line.split_once(" OK — "))
        .map(|(_, root)| std::path::PathBuf::from(root))
        .collect();
    let script = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/safe-push.sh"),
    )
    .expect("reads safe-push.sh");
    let staged = script
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("ADD_PATHS='"))
        .next_back()
        .and_then(|rest| rest.split_once('\''))
        .expect("ADD_PATHS is assigned in safe-push.sh")
        .0
        .to_owned();
    let directories: Vec<&str> = staged
        .split_whitespace()
        .filter_map(|path| path.strip_suffix('/'))
        .collect();
    assert!(directories.len() >= 8, "{directories:?}");
    for directory in directories {
        let root = instance.data().join(directory);
        assert!(
            read.contains(&root),
            "safe-push.sh stages {directory}/, which verify does not read: {said}"
        );
    }
}

/// SCENE: a door the box's watch did not see stops no data push. A line lands in the lines'
/// `objects/` with the record of heads and the mark left as they were (what a door inside one of
/// the box's holds leaves). A dry push says it would record and writes nothing; the first real
/// push to a bare remote records the stores opened as their program's alone, verifies again
/// and commits the door's line, whose name the record then holds; the second records nothing.
/// No person acts between them.
#[test]
fn a_door_the_watch_missed_heals_at_the_next_push() {
    let instance = fresh_instance("missed-door");
    let topic = suzatary_conversations::secretary::store::Kind::Topic;
    conversation(
        &instance,
        "2026-10-20-before",
        "Before",
        topic,
        vec![asked("before")],
    );
    let data = instance.data().to_path_buf();
    let remote = data.with_file_name("remote.git");
    let remote_path = remote.to_string_lossy().into_owned();
    git_as_ada(&data, &["init", "--quiet", "--bare", &remote_path]);
    git_as_ada(&data, &["init", "--quiet"]);
    git_as_ada(&data, &["add", "-A"]);
    git_as_ada(&data, &["commit", "--quiet", "-m", "the data tree"]);
    git_as_ada(&data, &["remote", "add", "origin", &remote_path]);
    git_as_ada(&data, &["push", "--quiet", "-u", "origin", "main"]);

    let lines = instance.secretary.line_store();
    let before = object_files(&lines);
    let kept: Vec<(std::path::PathBuf, Vec<u8>)> = [".heads", ".writes"]
        .iter()
        .map(|file| {
            (
                lines.join(file),
                std::fs::read(lines.join(file)).expect("the store's"),
            )
        })
        .collect();
    conversation(
        &instance,
        "2026-10-20-door",
        "Door",
        topic,
        vec![asked("by the door")],
    );
    for (path, bytes) in &kept {
        std::fs::write(path, bytes).expect("put back");
    }
    let door: Vec<String> = object_files(&lines).difference(&before).cloned().collect();
    assert!(!door.is_empty());
    assert!(
        !verify(&instance).status.success(),
        "verify finds the heads stale"
    );

    let push = |how: Push| {
        data_push(
            &data.join("instance.toml"),
            &data.with_file_name("code"),
            how,
        )
    };
    let dry = push(Push::Dry);
    let said = String::from_utf8_lossy(&dry.stderr);
    assert!(
        !dry.status.success() && said.contains("a push would record"),
        "{said}"
    );
    for (path, bytes) in &kept {
        assert_eq!(
            &std::fs::read(path).expect("there"),
            bytes,
            "a dry push writes nothing"
        );
    }

    let first = push(Push::Real);
    let said = String::from_utf8_lossy(&first.stderr);
    assert!(first.status.success(), "{said}");
    assert!(
        said.contains("recording the stores opened as their program's alone"),
        "{said}"
    );
    let pushed = git_as_ada(&remote, &["ls-tree", "-r", "--name-only", "main"]);
    let store = lines
        .file_name()
        .expect("a name")
        .to_string_lossy()
        .into_owned();
    for file in &door {
        assert!(
            pushed.contains(&format!("{store}/objects/{file}")),
            "{file} is pushed"
        );
    }
    let record = std::fs::read_to_string(lines.join(".heads")).expect("a record");
    assert!(
        door.iter()
            .any(|file| record.contains(file.trim_end_matches(".py"))),
        "the record names the door's line: {record}"
    );

    let second = push(Push::Real);
    let said = String::from_utf8_lossy(&second.stderr);
    assert!(
        second.status.success() && !said.contains("recording"),
        "{said}"
    );
    assert!(verify(&instance).status.success());
}

/// A data push run dry or for real.
#[derive(Clone, Copy)]
enum Push {
    Dry,
    Real,
}

/// `scripts/safe-push.sh` over the instance at `instance_file`, `code` its code repository.
fn data_push(
    instance_file: &std::path::Path,
    code: &std::path::Path,
    how: Push,
) -> std::process::Output {
    let script =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/safe-push.sh");
    let mut command = crate::binary::keyed_script(&script, code);
    match how {
        Push::Dry => command.arg("--dry"),
        Push::Real => command.arg("the push"),
    };
    command
        .env("SUZATARY_INSTANCE", instance_file)
        .env("GIT_AUTHOR_NAME", "Ada")
        .env("GIT_AUTHOR_EMAIL", "ada@example.test")
        .env("GIT_COMMITTER_NAME", "Ada")
        .env("GIT_COMMITTER_EMAIL", "ada@example.test")
        .output()
        .expect("the push runs")
}

/// `git` in `dir` as Ada, failing the test where it fails: its standard output.
fn git_as_ada(dir: &std::path::Path, args: &[&str]) -> String {
    let ran = std::process::Command::new("git")
        .args(["-c", "user.name=Ada", "-c", "user.email=ada@example.test"])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(ran.status.success(), "git {args:?}: {ran:?}");
    String::from_utf8_lossy(&ran.stdout).into_owned()
}

/// The file names in the store at `root`'s `objects/`.
fn object_files(root: &std::path::Path) -> std::collections::BTreeSet<String> {
    std::fs::read_dir(root.join("objects"))
        .expect("lists")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

/// An environment beside the instance file at `path`, so a test reads none of this process's.
fn env_beside(path: &std::path::Path) -> suzatary_cli::paths::Env {
    suzatary_cli::paths::Env::under(path.with_file_name("home"), path.with_file_name("run"))
}

/// One conversation of `kind` opened under `title`, its turns said in order, a minute apart.
fn conversation(
    instance: &Instance,
    id: &str,
    title: &str,
    kind: suzatary_conversations::secretary::store::Kind,
    turns: Vec<suzatary_conversations::secretary::model::Turn>,
) {
    use suzatary_conversations::secretary::store::Entry;
    let stores = instance.conversation_stores();
    let id = ConversationId::new(id).expect("a slug");
    let at = |minute: u32| {
        prodrome_data::literal::Datetime::new(2026, 10, 20, 9, minute, 0, 0).expect("an instant")
    };
    let opened = Entry::Opened {
        at: at(0),
        title: suzatary_memory::secretary::words::Words::kept(title.to_owned()),
        model: "scripted".to_owned(),
        kind,
    };
    transcript::start(stores.conversations(), &id, &opened).expect("opened");
    for (minute, turn) in (1..).zip(turns) {
        // A person's turn is the owner's, as the gate stamps it.
        let by = matches!(
            turn,
            suzatary_conversations::secretary::model::Turn::Person { .. }
        )
        .then(|| "owner".into());
        let said = Entry::Said {
            at: at(minute),
            turn,
            by,
        };
        transcript::push_older(stores.conversations(), &id, &said).expect("said");
    }
}

fn asked(text: &str) -> suzatary_conversations::secretary::model::Turn {
    suzatary_conversations::secretary::model::Turn::Person {
        text: text.to_owned(),
        references: Vec::new(),
        attachments: Vec::new(),
    }
}

fn answered(text: &str) -> suzatary_conversations::secretary::model::Turn {
    suzatary_conversations::secretary::model::Turn::Model {
        text: text.to_owned(),
        calls: Vec::new(),
    }
}

#[test]
fn the_digest_census_prints_counts_and_no_word() {
    use suzatary_conversations::secretary::store::Kind;
    use suzatary_digest::secretary::digest_line::Line;
    let instance = fresh_instance("census");
    let turns = (0..29)
        .flat_map(|k| {
            [
                asked(&format!("CENSUSWORDS asked {k}")),
                answered(&format!("CENSUSWORDS answered {k}")),
            ]
        })
        .collect();
    conversation(&instance, "2026-10-20-1", "Counted", Kind::Topic, turns);
    let remembering = suzatary_cli::wiring::Remembering::reader(&instance);
    let memories = remembering.memories();
    let read = memories.digests.reads().read().expect("the digest reads");
    let held = memories.hold().expect("held");
    let pending = read.pending();
    assert!(
        !pending.is_empty(),
        "the conversation is long enough to summarise"
    );
    for node in &pending {
        held.summarize(
            node,
            &Line::new("CENSUSWORDS summarised").expect("a line"),
            read.over(node).expect("children read"),
            suzatary_digest::model_name::ModelName::parse("joining").expect("a model"),
            prodrome_data::literal::Datetime::new(2026, 10, 20, 10, 0, 0, 0).expect("an instant"),
        )
        .expect("summarised");
    }
    drop(held);
    let mut said = Vec::new();
    suzatary_cli::commands::secretary::census(&instance, &mut said).expect("the census");
    let said = String::from_utf8(said).expect("utf-8");
    assert!(!said.contains("CENSUSWORDS"), "{said}");
    let census = suzatary_digest::secretary::digest_census::Census::of(
        &memories.digests.reads().read().expect("the digest reads"),
        &suzatary_digest::secretary::compaction::Compaction {
            ladder: instance.secretary.compactors.clone(),
        },
    );
    let current = census
        .count(|_, _, state| state == suzatary_digest::secretary::digest_census::State::Current);
    assert_eq!(current, pending.len());
    assert!(
        said.starts_with(&format!("all nodes: {current} current, 0 stale, ")),
        "{said}"
    );
}

/// The conversation `id` as the box reads it: its fold, which a reseal leaves as it was.
pub(crate) fn read_lines(
    instance: &Instance,
    id: &ConversationId,
) -> suzatary_conversations::secretary::store::Stored {
    let stores = instance.conversation_stores();
    transcript::read(stores.conversations(), id)
        .expect("reads")
        .stored()
        .clone()
}

fn line_objects(instance: &Instance) -> Vec<(prodrome_data::event::Hash, String)> {
    use suzatary_store::store::Reads as _;
    instance
        .conversation_stores()
        .lines
        .objects()
        .expect("reads")
        .into_iter()
        .map(|(name, object)| (name, prodrome_data::event::canonical_envelope(&object)))
        .collect()
}

pub(crate) fn migrated(
    instance: &Instance,
    apply: bool,
) -> (Option<suzatary_lines::secretary::rescrub::Done>, String) {
    let mut said = Vec::new();
    let done = suzatary_cli::commands::secretary::migrate_scrub(instance, apply, &mut said)
        .expect("the migration runs");
    (done, String::from_utf8(said).expect("utf-8"))
}

/// A conversation of lines locked before lines recorded their rules, scrubbed under rules that
/// missed a link's token and an SSN in them, the last of its words erased, then one line written
/// under the current rules.
pub(crate) fn written_before_the_rules(instance: &Instance) -> ConversationId {
    use prodrome_data::event::Actor;
    use suzatary_conversations::secretary::store::Entry;
    use suzatary_lines::secretary::line_event::LineEvent;
    use suzatary_memory::secretary::erasure::Erasure;
    use suzatary_memory::secretary::scrubbed_under::ScrubbedUnder;
    use suzatary_store::store::{Doc as _, Prodrome as _};

    let stores = instance.conversation_stores();
    let id = ConversationId::new("2026-10-25-1").expect("a slug");
    let at = |minute: u32| {
        prodrome_data::literal::Datetime::new(2026, 10, 25, 9, minute, 0, 0).expect("an instant")
    };
    let secret = "reset at https://example.test/r?token=s3cret, SSN 123-45-6789";
    let entries = [
        Entry::Opened {
            at: at(0),
            title: suzatary_memory::secretary::words::Words::kept("Café notes".to_owned()),
            model: "scripted".to_owned(),
            kind: suzatary_conversations::secretary::store::Kind::Topic,
        },
        Entry::Said {
            at: at(1),
            turn: asked(secret),
            by: Some("owner".into()),
        },
        Entry::Said {
            at: at(2),
            turn: answered(&format!("Noted — {secret}")),
            by: None,
        },
        Entry::Said {
            at: at(3),
            turn: asked("erase me: 482913 is my verification code"),
            by: Some("owner".into()),
        },
    ];
    let actor = Actor::new("assistant").expect("an actor");
    let entropy = suzatary_lines::nothing::Counting::default();
    let mut erasable = Vec::new();
    for (held, entry) in (0..).zip(&entries) {
        let (line, keys) = LineEvent::written_under(
            &ScrubbedUnder::Unversioned,
            id.clone(),
            actor.clone(),
            held,
            entry,
            &entropy,
        )
        .expect("a line");
        for key in &keys {
            stores.keys.set(&key.name(), key).expect("kept");
        }
        erasable = line.keys().cloned().collect();
        stores.lines.append(line).expect("appended");
    }
    let erasure = LineEvent::erasure(
        id.clone(),
        at(4),
        actor.clone(),
        4,
        erasable.into_iter().collect(),
        Erasure::Asked { by: actor },
    );
    stores.lines.append(erasure).expect("erased");
    transcript::push_older(
        stores.conversations(),
        &id,
        &Entry::Said {
            at: at(5),
            turn: asked("written under the current rules"),
            by: Some("owner".into()),
        },
    )
    .expect("pushed");
    id
}

pub(crate) fn kept_keys(instance: &Instance) -> std::collections::BTreeSet<String> {
    std::fs::read_dir(instance.secretary.line_keys())
        .expect("the keys")
        .map(|entry| {
            entry
                .expect("a key")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

/// The migration's laws. Lines locked under rules before the current ones, which missed what is
/// in them, read scrubbed under the current rules before and after a run. After `--apply`, every
/// slot's seal that opens is under the current rules and a second run appends nothing (a); no
/// key of a seal a reseal replaced is kept, so no old seal opens (b); the store only grows (d).
/// An erased slot stays erased, and a dry run writes nothing.
#[test]
fn migrate_scrub_reseals_every_stale_slot_once() {
    use suzatary_lines::secretary::rescrub::Census;

    let instance = fresh_instance("migrate-scrub");
    let id = written_before_the_rules(&instance);
    let before = read_lines(&instance, &id);
    let printed = format!("{before:?}");
    for caught in ["s3cret", "123-45-6789"] {
        assert!(
            !printed.contains(caught),
            "a stale slot read unscrubbed: {printed}"
        );
    }

    let objects = line_objects(&instance);
    let (done, said) = migrated(&instance, false);
    assert_eq!(done, None);
    assert!(
        said.contains(
            "6 line(s): 3 slot(s) to seal again, 1 under the current rules, 1 erased, 0 withheld, 0 that do not open"
        ),
        "{said}"
    );
    assert_eq!(line_objects(&instance), objects, "a dry run writes nothing");

    let keys_before = kept_keys(&instance);
    let (done, said) = migrated(&instance, true);
    let done = done.expect("a run");
    assert_eq!((done.resealed, done.destroyed), (3, 4), "{said}");
    let after = line_objects(&instance);
    let kept: std::collections::BTreeMap<_, _> = after.iter().cloned().collect();
    for (name, print) in &objects {
        let now = kept.get(name).expect("no name is let go");
        let whole = prodrome_data::event::parse_envelope::<
            suzatary_lines::secretary::line_event::LineEvent,
        >(
            &suzatary_lines::secretary::line_event::LineVocabulary,
            print,
        )
        .expect("a line");
        let husk = match &whole {
            prodrome_data::event::Envelope::Change(change) => {
                prodrome_data::husk::HuskObject::of(change).map(|husk| husk.print())
            }
            _ => None,
        };
        assert!(
            now == print || Some(now) == husk.as_ref(),
            "a whole stays, or is its husk"
        );
    }
    assert_eq!(after.len(), objects.len() + 3, "one reseal per stale slot");
    assert!(
        said.contains("let go 4 object(s)"),
        "the three replaced seals and the erased slot are kept as husks: {said}"
    );
    let stores = instance.conversation_stores();
    let dead = suzatary_lines::secretary::prune::census(stores.conversations(), usize::MAX)
        .expect("a census")
        .dead;
    assert!(
        dead.is_empty(),
        "no migration leaves a whole dead copy: {dead:?}"
    );
    assert_eq!(
        read_lines(&instance, &id),
        before,
        "every slot reads the same words"
    );

    let stores = instance.conversation_stores();
    assert_eq!(
        suzatary_lines::secretary::rescrub::census(stores.conversations()).expect("reads"),
        Census {
            lines: 6,
            current: 4,
            stale: 0,
            erased: 1,
            unopened: Vec::new(),
            withheld: Vec::new(),
        }
    );
    let keys_after = kept_keys(&instance);
    assert_eq!(
        keys_before.difference(&keys_after).count(),
        4,
        "the three replaced seals' keys and the erased slot's are destroyed"
    );
    assert_eq!(
        keys_after.difference(&keys_before).count(),
        3,
        "one key per reseal"
    );

    let (done, said) = migrated(&instance, true);
    let done = done.expect("a run");
    assert_eq!(
        (done.resealed, done.destroyed),
        (0, 0),
        "a second run appends nothing"
    );
    assert!(said.contains("let go 0 object(s)"), "{said}");
    assert_eq!(line_objects(&instance), after);
}

/// A run stopped after it appended its reseals and before its sweep leaves every slot readable
/// with the same words (c); the next run appends nothing and destroys what was left.
#[test]
fn migrate_scrub_stopped_and_run_again_reads_the_same() {
    let instance = fresh_instance("migrate-scrub-stopped");
    let id = written_before_the_rules(&instance);
    let before = read_lines(&instance, &id);
    let stores = instance.conversation_stores();
    let at = prodrome_data::literal::Datetime::new(2026, 10, 25, 10, 0, 0, 0).expect("an instant");
    let appended =
        suzatary_lines::secretary::rescrub::reseal(stores.conversations(), at).expect("reseals");
    assert_eq!(appended, 3);
    assert_eq!(
        read_lines(&instance, &id),
        before,
        "both seals read the same words"
    );
    let (done, _) = migrated(&instance, true);
    let done = done.expect("a run");
    assert_eq!((done.resealed, done.destroyed), (0, 4));
    assert_eq!(read_lines(&instance, &id), before);
}

/// A slot whose key is lost opens under no seal, and reads as missing before and after.
#[test]
fn migrate_scrub_names_a_slot_whose_key_is_lost_and_seals_the_rest() {
    let instance = fresh_instance("migrate-scrub-lost");
    written_before_the_rules(&instance);
    let objects = line_objects(&instance);
    let keys_dir = instance.secretary.line_keys();
    let lost = std::fs::read_dir(&keys_dir)
        .expect("the keys")
        .map(|entry| entry.expect("a key").path())
        .find(|path| {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let named = |print: &String| print.contains(name);
            objects
                .iter()
                .any(|(_, print)| named(print) && print.contains("Locked("))
                && !objects
                    .iter()
                    .any(|(_, print)| print.contains("Erased(") && named(print))
        })
        .expect("a stale key a line names and no erasure does");
    std::fs::remove_file(&lost).expect("the key is lost");
    let (_, said) = migrated(&instance, false);
    assert!(
        said.contains("does not open, its key is lost: 2026-10-25-1 at"),
        "{said}"
    );
    let (done, said) = migrated(&instance, true);
    assert_eq!(done.expect("a run").resealed, 2, "{said}");
}

/// The lines pushed, the vault older than the run: a reseal that does not open here supersedes
/// nothing, so the next run seals each slot again before it destroys.
#[test]
fn migrate_scrub_restored_without_the_reseals_keys_destroys_no_old_key() {
    let instance = fresh_instance("migrate-scrub-restored");
    let id = written_before_the_rules(&instance);
    let before = read_lines(&instance, &id);
    let vaulted = kept_keys(&instance);
    let stores = instance.conversation_stores();
    let at = prodrome_data::literal::Datetime::new(2026, 10, 25, 10, 0, 0, 0).expect("an instant");
    let appended =
        suzatary_lines::secretary::rescrub::reseal(stores.conversations(), at).expect("reseals");
    assert_eq!(appended, 3);
    let keys_dir = instance.secretary.line_keys();
    for new in kept_keys(&instance).difference(&vaulted) {
        std::fs::remove_file(keys_dir.join(new)).expect("the reseal's key was never vaulted");
    }

    let destroyed = transcript::sweep(stores.conversations()).expect("sweeps");
    assert_eq!(destroyed, 1, "only the erased slot's key goes");
    assert_eq!(
        read_lines(&instance, &id),
        before,
        "every slot still reads its old seal"
    );

    let (done, said) = migrated(&instance, true);
    let done = done.expect("a run");
    assert_eq!((done.resealed, done.destroyed), (3, 3), "{said}");
    assert_eq!(read_lines(&instance, &id), before);
    let (done, _) = migrated(&instance, true);
    let done = done.expect("a run");
    assert_eq!((done.resealed, done.destroyed), (0, 0));
}

/// Over a lines directory with no instance and no key, by the reading before the claim and by the
/// claim's.
#[test]
fn owed_compare_reads_a_copy_and_changes_nothing() {
    use suzatary_conversations::secretary::model::Turn;
    use suzatary_conversations::secretary::store::{Entry, Kind};
    use suzatary_lines::secretary::transcript;
    use suzatary_memory::secretary::words::Words;
    let dir = temp_dir("owed-compare");
    let at = |minute: u32| {
        suzatary_base::capability::Datetime::new(2026, 11, 18, 9, minute, 0, 0).expect("an instant")
    };
    {
        let stores = suzatary_io_chains::conversations::ConversationStores::open(
            dir.join("lines"),
            dir.join("keys"),
            dir.join("runs"),
            Arc::new(suzatary_base::capability::Nothing),
            Arc::new(suzatary_base::capability::Nothing),
        );
        let id = ConversationId::new("2026-11-18-1").expect("an id");
        transcript::start(
            stores.conversations(),
            &id,
            &Entry::Opened {
                at: at(0),
                title: Words::kept("Permits".to_owned()),
                model: "a-cli/small".to_owned(),
                kind: Kind::Topic,
            },
        )
        .expect("opened");
        transcript::push_older(
            stores.conversations(),
            &id,
            &Entry::Said {
                at: at(10),
                turn: Turn::Person {
                    text: "Which permit comes first?".to_owned(),
                    references: Vec::new(),
                    attachments: Vec::new(),
                },
                by: None,
            },
        )
        .expect("said");
    }
    let files = |root: &std::path::Path| -> Vec<(std::path::PathBuf, Vec<u8>)> {
        let mut files = Vec::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(at) = pending.pop() {
            for entry in std::fs::read_dir(&at).expect("a directory") {
                let path = entry.expect("an entry").path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    files.push((path.clone(), std::fs::read(&path).expect("reads")));
                }
            }
        }
        files.sort();
        files
    };
    let before = files(&dir.join("lines"));
    let mut out = Vec::new();
    suzatary_cli::commands::secretary::owed_compare(&dir.join("lines"), at(30), &mut out)
        .expect("compared");
    let printed = String::from_utf8(out).expect("text");
    assert!(
        printed
            .contains("2026-11-18-1: owed [0], by the claim [0]; a start sent [0], the first start claims [0]; past the bound alone []; the turns keep their order"),
        "{printed}"
    );
    assert!(
        printed.ends_with(
            "1 conversations: 1 turns owed, 1 a start sent, 0 reordered, 0 that do not fold; 0 turns owed by one reading alone, 0 the first start claims that no start sent; 0 conversations whose next write that asks nothing writes the box's sentence\n"
        ),
        "{printed}"
    );
    assert_eq!(files(&dir.join("lines")), before, "the store is as it was");
    assert!(
        suzatary_cli::commands::secretary::owed_compare(&dir.join("none"), at(30), &mut Vec::new())
            .is_err(),
        "no store is refused, not created"
    );
    assert!(!dir.join("none").exists());
}
