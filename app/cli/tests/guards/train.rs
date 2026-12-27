//! What the box's merge-train scripts leave to guard: the nightly gate (`scripts/train.sh nightly`
//! on a stub gate), the roadmap's push door (`scripts/roadmap-push.sh`), and the release
//! cut's purity. The table's and the run's own laws are `app/tooling/tests`.

use super::Scratch;
use super::repo;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const CHANGELOG: &str =
    "# Changelog\n\n## [Unreleased]\n\n## [0.1.0] - 2026-01-01\n\n- the first release\n";

/// A command that reads no global or system git configuration and commits as one
/// fixed identity, so the operator's own hooks and settings cannot reach the fixture.
fn isolated(mut cmd: Command) -> Command {
    cmd.env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t");
    cmd
}

fn run(cmd: &mut Command, what: &str) -> String {
    let out = cmd.output().unwrap_or_else(|e| panic!("{what}: {e}"));
    assert!(
        out.status.success(),
        "{what}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn run_git(cwd: &Path, args: &[&str]) -> String {
    let mut cmd = isolated(Command::new("git"));
    run(cmd.args(args).current_dir(cwd), &format!("git {args:?}"))
}

fn write(dir: &Path, rel: &str, content: &str) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("parent dirs");
    std::fs::write(&path, content).unwrap_or_else(|e| panic!("{rel}: {e}"));
}

fn text(out: &[u8]) -> String {
    String::from_utf8_lossy(out).into_owned()
}

/// The release fixture's instance file, `{data}` and `{key}` filled in: `ada` writes the roadmap as
/// `adalogin`, `bea` has no public name, and the upkeep chain is a third, `ops`, so a filer that
/// spelled the roadmap's name would miss it.
const RELEASE_INSTANCE: &str = r#"repo = "{data}"
[signatures]
root = "{key}"
[[chains]]
name = "life"
events = "events"
untrusted = ["triage"]
actors = ["assistant", "ada", "bea", "triage"]
owner = "ada"
[[chains]]
name = "roadmap"
events = "{data}/roadmap"
untrusted = []
actors = ["adalogin", "assistant"]
owner = "adalogin"
[chains.public_names]
ada = "adalogin"
assistant = "assistant"
[[chains]]
name = "ops"
events = "events-ops"
untrusted = ["triage"]
actors = ["assistant", "ada", "bea", "triage"]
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
"#;

const PLAN: &str = "base = 1\n\n[[release]]\ntodo = \"alpha\"\nmajor = 1\nminor = 1\n\n\
                    [[release]]\ntodo = \"calendarlinks\"\nmajor = 1\nminor = 2\n\n\
                    [[release]]\ntodo = \"suzatarytwo\"\nmajor = 2\nminor = 0\n";

/// The deployment a release reads, under `data`: the roadmap store in a clone of `roadmap.git` with
/// its plan, the upkeep chain `ops`, the lists doors 1 and 2 read, and the instance naming them.
fn a_release_deployment(data: &Path) -> PathBuf {
    use prodrome_term::fpl;
    use suzatary_record::record::{GENESIS, MarkupSource, mk_authored, open, stored};
    let at = prodrome_data::literal::Datetime::new(2026, 9, 1, 9, 0, 0, 0).expect("an instant");
    let todo = |id: &str, actor: &str, spec| {
        mk_authored(
            id,
            at,
            actor,
            "todo",
            at,
            MarkupSource::escaped(&format!("the {id} item")),
            spec,
            vec!["a fixture".to_owned()],
            "",
            MarkupSource::empty(),
            None,
            Vec::new(),
            Vec::new(),
            "",
        )
        .expect("a record")
    };
    let roadmap = data.join("roadmap");
    let store = open(roadmap.clone(), prodrome_data::policy::Untrusted::none());
    let items = ["alpha", "bravo", "calendarlinks"];
    let mut terms = vec![fpl::mk_flat(0.6).expect("a term")];
    terms.extend(
        items
            .iter()
            .map(|i| fpl::mk_ref((*i).to_owned()).expect("a ref")),
    );
    let mut events = vec![todo(
        "suzatarytwo",
        "adalogin",
        fpl::mk_conj(terms, -4.0).expect("a conjunction"),
    )];
    events.extend(
        items
            .iter()
            .map(|i| todo(i, "adalogin", fpl::mk_flat(0.7).expect("a term"))),
    );
    events.push(prodrome_todo::event::mk_completed("alpha", at, "adalogin", "").expect("an event"));
    for event in events {
        suzatary_store::store::append_to(&store, GENESIS, stored(event)).expect("appends");
    }
    let ops = open(
        data.join("events-ops"),
        prodrome_data::policy::Untrusted::none(),
    );
    let opsonly = stored(todo("opsonly", "ada", fpl::mk_flat(0.7).expect("a term")));
    suzatary_store::store::append_to(&ops, GENESIS, opsonly).expect("appends");
    write(&roadmap, "charter.toml", "public = true\n");
    write(
        &roadmap,
        ".gitignore",
        suzatary_io_chains::ignores::PUBLIC_CHARTER,
    );
    write(&roadmap, "flake.lock", &pinned("0".repeat(40).as_str()));
    write(
        &roadmap,
        "releases.toml",
        &format!("genesis = \"{}\"\n{PLAN}", genesis_of(&roadmap)),
    );
    run(
        isolated(Command::new(drawing(data)))
            .args(["prodrome", "draw", "--store"])
            .arg(&roadmap)
            .args(["--link", "https://example.test/roadmap/"]),
        "the first draw",
    );
    run_git(
        data,
        &["init", "-q", "--bare", "-b", "master", "roadmap.git"],
    );
    run_git(&roadmap, &["init", "-q", "-b", "master"]);
    run_git(&roadmap, &["remote", "add", "origin", "../roadmap.git"]);
    run_git(&roadmap, &["add", "-A"]);
    run_git(&roadmap, &["commit", "-q", "-m", "The roadmap begins"]);
    run_git(&roadmap, &["push", "-q", "-u", "origin", "master"]);
    std::fs::create_dir_all(data.join("local")).expect("the box-local tier");
    write(data, "local/personal-terms.txt", "zzperson\n");
    write(data, "local/context-terms.txt", "zzcontext\n");
    std::fs::create_dir_all(data.join("scripts")).expect("scripts");
    std::fs::copy(
        repo().join("scripts/secret-rules.toml"),
        data.join("scripts/secret-rules.toml"),
    )
    .expect("the secret rules");
    let path = data.join("instance.toml");
    let file = RELEASE_INSTANCE
        .replace("{data}", &data.display().to_string())
        .replace("{key}", suzatary_connect::cast::keys::root().as_str());
    std::fs::write(&path, file).expect("an instance file");
    path
}

fn genesis_of(store: &Path) -> String {
    std::fs::read_dir(store.join("objects"))
        .expect("the objects")
        .flatten()
        .map(|entry| entry.path())
        .find(|path| std::fs::read_to_string(path).is_ok_and(|t| t.starts_with("Genesis(")))
        .and_then(|path| Some(path.file_stem()?.to_string_lossy().into_owned()))
        .expect("a genesis")
}

fn pinned(rev: &str) -> String {
    format!(
        "{{\n  \"nodes\": {{\n    \"suzatary\": {{\n      \"locked\": {{\n        \"rev\": \"{rev}\"\n      }}\n    }}\n  }}\n}}\n"
    )
}

/// The binary under test, drawing the roadmap's pictures with the design system this test's shell
/// names: a cargo build has no package of its own, and a gate refuses an inherited `TYPST_` name.
fn drawing(data: &Path) -> PathBuf {
    suzatary_testkit::fake_program(
        &data.join("bin"),
        "suzatary-drawing",
        &format!(
            "#!/bin/sh\nTYPST_PACKAGE_PATH='{}' exec '{}' \"$@\"\n",
            std::env::var("TYPST_PACKAGE_PATH").unwrap_or_default(),
            super::binary::path()
        ),
    )
}

fn release_env(instance: &Path) -> Vec<(&'static str, String)> {
    let data = instance.parent().expect("the instance's directory");
    for dir in ["home", "run"] {
        std::fs::create_dir_all(data.join(dir)).expect("a scratch directory");
    }
    vec![
        ("SUZATARY_INSTANCE", instance.display().to_string()),
        ("SUZATARY_TRAIN_BIN", drawing(data).display().to_string()),
        // A login session's, as the box's operator has: the binary's paths live under them.
        ("HOME", data.join("home").display().to_string()),
        ("XDG_RUNTIME_DIR", data.join("run").display().to_string()),
        (
            suzatary_signatures::signatures::BOX_KEY,
            suzatary_connect::cast::keys::ROOT.to_owned(),
        ),
        (
            suzatary_signatures::signatures::AGENT_KEY,
            suzatary_connect::cast::keys::AGENT.to_owned(),
        ),
        (
            suzatary_mail::mail::dedup_key::DEDUP_KEY,
            suzatary_connect::cast::keys::DEDUP.to_owned(),
        ),
    ]
}

/// THE VERSION IS NO COMPILED INPUT: what a release cut writes is included by no crate's source or
/// build script, so a release moves no crate's input and no gate key.
#[test]
fn a_release_cut_changes_no_file_a_crate_compiles() {
    let app = repo().join("app");
    let cut: Vec<PathBuf> = ["CHANGELOG.md", "app/release.toml"]
        .iter()
        .map(|p| repo().join(p))
        .map(|p| std::fs::canonicalize(&p).unwrap_or(p))
        .collect();
    let paths: Vec<PathBuf> = super::includes::includes(&app)
        .iter()
        .map(super::includes::Include::target)
        .map(|p| std::fs::canonicalize(&p).unwrap_or(p))
        .collect();
    assert!(!paths.is_empty(), "the scan finds the crates' includes");
    for path in &paths {
        assert!(!cut.contains(path), "a crate includes {}", path.display());
        assert!(
            !path.ends_with("releases.toml"),
            "a crate compiles a release plan in: {}",
            path.display()
        );
    }
    for crate_ in std::fs::read_dir(&app).expect("app/").flatten() {
        assert!(
            !crate_.path().join("build.rs").exists(),
            "{} has a build script, which could read the release",
            crate_.path().display()
        );
    }
}

fn roadmap_origin(data: &Path, args: &[&str]) -> String {
    run_git(&data.join("roadmap.git"), args)
}

/// The `Completed` events of `todo` in the store `dir` under `data`, as (actor, note).
fn completions(data: &Path, dir: &str, todo: &str) -> Vec<(String, String)> {
    suzatary_record::record::open(data.join(dir), prodrome_data::policy::Untrusted::none())
        .events()
        .expect("the store reads")
        .iter()
        .filter_map(|e| {
            match <suzatary_record::record::ChainEvent as prodrome_reading::sides::Sided>::on_side(
                e,
            ) {
                Some(suzatary_record::record::TodoEvent {
                    header,
                    kind: suzatary_record::record::EventKind::Completed { note },
                }) if header.todo.as_str() == todo => {
                    Some((header.actor.as_str().to_owned(), note.clone()))
                }
                _ => None,
            }
        })
        .collect()
}

/// The roadmap's origin's master written out, read as a store: what a visitor reads.
fn published_roadmap(data: &Path, name: &str) -> PathBuf {
    let out = data.join(name);
    let _ = std::fs::remove_dir_all(&out);
    run_git(
        data,
        &[
            "clone",
            "-q",
            "roadmap.git",
            &out.file_name().expect("a name").to_string_lossy(),
        ],
    );
    out
}

/// A commit holding a term the lists name stays in the clone and the push names where, never the
/// word, filing one upkeep todo however many pushes it refuses, which the next push completes.
#[test]
fn roadmap_push_refuses_a_range_door_2_refuses() {
    let scratch = Scratch::new("train-roadmap-push-refused");
    let data = scratch.join("data");
    std::fs::create_dir_all(&data).expect("a data root");
    let instance = a_release_deployment(&data);
    let env = release_env(&instance);
    let roadmap = data.join("roadmap");
    let before = roadmap_origin(&data, &["rev-parse", "master"]);
    write(&roadmap, "notes.md", "a note about zzperson\n");
    run_git(&roadmap, &["add", "notes.md"]);
    run_git(&roadmap, &["commit", "-q", "-m", "a note"]);
    let push = || {
        isolated(Command::new(repo().join("scripts/roadmap-push.sh")))
            .arg(&roadmap)
            .args(["master", "."])
            .envs(env.iter().map(|(k, v)| (*k, v.as_str())))
            .env("SUZATARY_BIN", drawing(&data))
            .output()
            .expect("roadmap-push.sh runs")
    };
    let out = push();
    let said = text(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(said.contains("notes.md:1"), "{said}");
    assert!(!said.contains("zzperson"), "{said}");
    assert_eq!(
        roadmap_origin(&data, &["rev-parse", "master"]),
        before,
        "nothing is pushed"
    );
    let filed = || -> Vec<String> {
        suzatary_record::record::open(
            data.join("events-ops"),
            prodrome_data::policy::Untrusted::none(),
        )
        .events()
        .expect("the upkeep chain reads")
        .iter()
        .filter_map(|e| {
            match <suzatary_record::record::ChainEvent as prodrome_reading::sides::Sided>::on_side(
                e,
            ) {
                Some(suzatary_record::record::TodoEvent {
                    header,
                    kind: suzatary_record::record::EventKind::Authored(made),
                }) if header.todo.as_str().starts_with("publicpush") => {
                    Some(made.detail.as_str().to_owned())
                }
                _ => None,
            }
        })
        .collect()
    };
    let [detail] = &filed()[..] else {
        panic!("one upkeep todo: {:?}", filed())
    };
    assert!(
        detail.contains("`notes.md:1`") && !detail.contains("zzperson"),
        "{detail}"
    );
    let again = push();
    assert_eq!(again.status.code(), Some(1), "{}", text(&again.stderr));
    assert_eq!(
        filed().len(),
        1,
        "a refusal of the same hits files nothing more"
    );
    run_git(&roadmap, &["reset", "-q", "--hard", "origin/master"]);
    write(&roadmap, "notes.md", "a note\n");
    run_git(&roadmap, &["add", "notes.md"]);
    run_git(&roadmap, &["commit", "-q", "-m", "a note"]);
    let mended = push();
    assert!(mended.status.success(), "{}", text(&mended.stderr));
    assert!(
        text(&mended.stderr).contains("completed todo:ops/publicpush"),
        "{}",
        text(&mended.stderr)
    );
}

/// The public store's `.gitignore` as before the mark of the last hold, committed and pushed, so a
/// migration changes it.
fn before_the_mark(roadmap: &Path) {
    write(roadmap, ".gitignore", "/.heads\n/.lock\n/_site\n");
    run_git(
        roadmap,
        &["commit", "-q", "-m", "before the mark", "--", ".gitignore"],
    );
    run_git(roadmap, &["push", "-q", "origin", "HEAD:master"]);
    run_git(roadmap, &["fetch", "-q", "origin"]);
}

/// The file `roadmap-push.sh` keeps while a join's record is owed.
fn owed_record(roadmap: &Path) -> PathBuf {
    PathBuf::from(run_git(
        roadmap,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "suzatary-record-owed",
        ],
    ))
}

/// A push that joins origin's commits records the clone's heads after the merge, a record left owed
/// is done by the next pass, and the push commits the store's `.gitignore` only in the present
/// form (`suzatary_io_chains::ignores`).
#[test]
fn roadmap_push_records_a_join_and_commits_the_store_s_own_gitignore() {
    let scratch = Scratch::new("train-roadmap-push-join");
    let data = scratch.join("data");
    std::fs::create_dir_all(&data).expect("a data root");
    let instance = a_release_deployment(&data);
    let env = release_env(&instance);
    let roadmap = data.join("roadmap");
    before_the_mark(&roadmap);
    let elsewhere = published_roadmap(&data, "elsewhere");
    let at = prodrome_data::literal::Datetime::new(2026, 9, 2, 9, 0, 0, 0).expect("an instant");
    suzatary_record::record::open(&elsewhere, prodrome_data::policy::Untrusted::none())
        .append(suzatary_record::record::stored(
            prodrome_todo::event::mk_completed("calendarlinks", at, "ada", "").expect("an event"),
        ))
        .expect("appended elsewhere");
    let drawn = Command::new(drawing(&data))
        .args(["prodrome", "draw", "--store", &elsewhere.to_string_lossy()])
        .output()
        .expect("the binary runs");
    assert!(drawn.status.success(), "{}", text(&drawn.stderr));
    run_git(
        &elsewhere,
        &["add", "objects", "roadmap.svg", "roadmap-dark.svg"],
    );
    run_git(&elsewhere, &["commit", "-q", "-m", "elsewhere"]);
    run_git(&elsewhere, &["push", "-q", "origin", "HEAD:master"]);
    write(
        &roadmap,
        ".gitignore",
        suzatary_io_chains::ignores::PUBLIC_CHARTER,
    );
    let push = || {
        isolated(Command::new(repo().join("scripts/roadmap-push.sh")))
            .arg(&roadmap)
            .args(["master", "."])
            .envs(env.iter().map(|(k, v)| (*k, v.as_str())))
            .env("SUZATARY_BIN", drawing(&data))
            .output()
            .expect("roadmap-push.sh runs")
    };
    let out = push();
    assert!(out.status.success(), "{}", text(&out.stderr));
    let recorded = prodrome_dag::dag::Heads::parse(
        &std::fs::read_to_string(roadmap.join(".heads")).expect("a record"),
    )
    .expect("parses");
    let held = std::fs::read_dir(roadmap.join("objects"))
        .expect("objects")
        .count();
    assert_eq!(recorded.count(), held, "the merged object is in the record");
    assert_eq!(
        roadmap_origin(&data, &["show", "master:.gitignore"]),
        suzatary_io_chains::ignores::PUBLIC_CHARTER.trim_end(),
    );

    let owed = owed_record(&roadmap);
    assert!(!owed.exists(), "a record done is owed no more");
    std::fs::remove_file(roadmap.join(".heads")).expect("the record goes");
    std::fs::write(&owed, "").expect("a record left owed by a pass that failed");
    let again = push();
    assert!(again.status.success(), "{}", text(&again.stderr));
    assert!(text(&again.stderr).contains("nothing to push"));
    assert!(
        roadmap.join(".heads").exists(),
        "the owed record is done first"
    );
    assert!(!owed.exists());

    write(
        &roadmap,
        ".gitignore",
        "/.heads\n/.lock\n/_site\n/.writes\n/notes.md\n",
    );
    let refused = push();
    assert_ne!(refused.status.code(), Some(0));
    assert!(
        text(&refused.stderr).contains("not a public store's own"),
        "{}",
        text(&refused.stderr)
    );
}

/// A clone holding no new object and no commit its origin lacks returns at once, reaching no remote
/// and drawing nothing.
#[test]
fn roadmap_push_with_nothing_new_reaches_no_remote() {
    let scratch = Scratch::new("train-roadmap-push-quiet");
    let data = scratch.join("data");
    std::fs::create_dir_all(&data).expect("a data root");
    let instance = a_release_deployment(&data);
    let env = release_env(&instance);
    let roadmap = data.join("roadmap");
    run_git(
        &roadmap,
        &["remote", "set-url", "origin", "/nonexistent/roadmap.git"],
    );
    std::fs::remove_file(roadmap.join("roadmap.svg")).expect("the picture goes");
    run_git(&roadmap, &["checkout", "-q", "--", "roadmap.svg"]);
    let out = isolated(Command::new(repo().join("scripts/roadmap-push.sh")))
        .arg(&roadmap)
        .args(["master", "."])
        .envs(env.iter().map(|(k, v)| (*k, v.as_str())))
        .env("SUZATARY_BIN", "/nonexistent/suzatary")
        .output()
        .expect("roadmap-push.sh runs");
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(
        text(&out.stderr).contains("nothing to push"),
        "{}",
        text(&out.stderr)
    );
}

/// At the mount `ada` writes under its public name, and `bea`, which has none, is refused before
/// the store holds anything, naming the actor and the chain.
#[test]
fn a_write_by_an_actor_with_no_public_name_is_refused_at_the_mount() {
    let scratch = Scratch::new("train-roadmap-names");
    let data = scratch.join("data");
    std::fs::create_dir_all(&data).expect("a data root");
    let instance = a_release_deployment(&data);
    let done = |actor: &str, todo: &str| {
        crate::binary::keyed()
            .args(["--instance", &instance.to_string_lossy()])
            .args(["todo", "--chain", "roadmap", "done", todo, "--actor", actor])
            .output()
            .expect("the binary runs")
    };
    let refused = done("bea", "bravo");
    assert!(!refused.status.success(), "an unnamed actor wrote");
    assert!(
        text(&refused.stderr).contains("chain roadmap is public, and bea has no public name there"),
        "{}",
        text(&refused.stderr)
    );
    assert!(
        completions(&data, "roadmap", "bravo").is_empty(),
        "nothing is stored"
    );
    let taken = done("ada", "bravo");
    assert!(taken.status.success(), "{}", text(&taken.stderr));
    assert_eq!(
        completions(&data, "roadmap", "bravo"),
        vec![("adalogin".to_owned(), String::new())],
        "the event names the public name"
    );
}

/// An origin, the author's clone that moves master, and the operator's clone the nightly gate runs
/// in, with a stub merge gate that is red where the tree holds a file its half names.
struct Night {
    scratch: Scratch,
}

/// The stub merge gate: it records its arguments and the commit it ran on, and a half is red where
/// the tree holds `broken` (tree) or `broken-live` (live), its output ending as the real gate's
/// summary does.
const GATE: &str = r#"#!/bin/sh
echo "$* $(git rev-parse HEAD)" >>"$TRAIN_PROBES"
case "$*" in
  *--no-live*) bad=broken ;;
  *--only-live*) bad=broken-live ;;
  *) exit 64 ;;
esac
test -e "$bad" || exit 0
[ "$bad" != broken-live ] || {
  mkdir -p "$SUZATARY_GATE_EVIDENCE/stub-$(git rev-parse HEAD | cut -c1-12)"
  printf '\033[31m✖ pages: a *starred* #scene (12ms)\033[39m\n  Error: the page said something\n' >&2
}
printf 'stub             FAILED (1)\n==> the failing steps'"'"' last lines\n--- stub\n%s is in the tree\n' "$bad" >&2
exit 1
"#;

impl Night {
    fn new(name: &str) -> Self {
        let night = Night {
            scratch: Scratch::new(&format!("night-{name}")),
        };
        let root = &*night.scratch;
        run_git(
            root,
            &["init", "-q", "--bare", "-b", "master", "origin.git"],
        );
        run_git(root, &["init", "-q", "-b", "master", "author"]);
        let author = night.author();
        run_git(&author, &["remote", "add", "origin", "../origin.git"]);
        write(&author, "CHANGELOG.md", CHANGELOG);
        run_git(&author, &["add", "-A"]);
        run_git(&author, &["commit", "-q", "-m", "seed"]);
        run_git(&author, &["push", "-q", "origin", "master"]);
        run_git(root, &["clone", "-q", "origin.git", "work"]);
        let _ = suzatary_testkit::fake_program(&root.join("bin"), "gate", GATE);
        night
    }

    fn author(&self) -> PathBuf {
        self.scratch.join("author")
    }

    fn work(&self) -> PathBuf {
        self.scratch.join("work")
    }

    fn master_moves(&self, files: &[(&str, &str)]) {
        let author = self.author();
        for (path, content) in files {
            write(&author, path, content);
        }
        run_git(&author, &["add", "-A"]);
        run_git(&author, &["commit", "-q", "-m", "master moves"]);
        run_git(&author, &["push", "-q", "origin", "master"]);
    }

    fn master_drops(&self, path: &str) {
        let author = self.author();
        run_git(&author, &["rm", "-q", path]);
        run_git(&author, &["commit", "-q", "-m", "master drops a file"]);
        run_git(&author, &["push", "-q", "origin", "master"]);
    }

    fn origin_master(&self) -> String {
        run_git(&self.scratch.join("origin.git"), &["rev-parse", "master"])
    }

    fn probes(&self) -> PathBuf {
        self.scratch.join("probes")
    }

    /// The gate's runs, as the stub recorded them, sorted.
    fn runs(&self) -> Vec<String> {
        let mut runs: Vec<String> = std::fs::read_to_string(self.probes())
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect();
        runs.sort();
        runs
    }

    /// `scripts/train.sh <args>` in the operator's clone, in the `.#triage` shell as the train sees
    /// it, with none of the variables a gate's steps read inherited from this test's own
    /// environment (cargo's, or a gate's that runs these tests).
    fn command(&self, args: &[&str], env: &[(&str, &str)]) -> Command {
        let mut cmd = isolated(Command::new(repo().join("scripts").join("train.sh")));
        for (name, _) in std::env::vars_os() {
            let name = name.to_string_lossy();
            if ["SUZATARY_", "CARGO", "RUST", "PROPTEST_", "TYPST"]
                .iter()
                .any(|family| name.starts_with(family))
                || [
                    "NODE_OPTIONS",
                    "LD_PRELOAD",
                    "LD_LIBRARY_PATH",
                    "LIBRARY_PATH",
                ]
                .contains(&&*name)
            {
                cmd.env_remove(&*name);
            }
        }
        cmd.args(args)
            .current_dir(self.work())
            .env("IN_NIX_SHELL", "impure")
            .env("SUZATARY_SHELL", "triage")
            .env("SUZATARY_SHELL_SETS", "")
            .env("SUZATARY_TRAIN_GATE", self.scratch.join("bin/gate"))
            .env("TRAIN_PROBES", self.probes())
            .envs(env.iter().copied());
        cmd
    }

    fn train(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        self.command(args, env).output().expect("train.sh runs")
    }
}

/// The todos the nightly gate filed on the fixture's chain stored at `events`, by id, with their
/// details.
fn nightly_todos_in(data: &Path, events: &str) -> BTreeMap<String, String> {
    suzatary_record::record::open(data.join(events), prodrome_data::policy::Untrusted::none())
        .events()
        .expect("the chain reads")
        .iter()
        .filter_map(|e| {
            match <suzatary_record::record::ChainEvent as prodrome_reading::sides::Sided>::on_side(
                e,
            ) {
                Some(suzatary_record::record::TodoEvent {
                    header,
                    kind: suzatary_record::record::EventKind::Authored(made),
                }) if header.todo.as_str().starts_with("nightly")
                    && header.actor.as_str() == "assistant" =>
                {
                    Some((
                        header.todo.as_str().to_owned(),
                        made.detail.as_str().to_owned(),
                    ))
                }
                _ => None,
            }
        })
        .collect()
}

/// A night's start: a data root, the release deployment in it, and its environment.
fn a_night(name: &str) -> (Night, PathBuf, Vec<(&'static str, String)>) {
    let night = Night::new(name);
    let data = night.scratch.join("data");
    std::fs::create_dir_all(&data).expect("a data root");
    run_git(&data, &["init", "-q"]);
    let env = release_env(&a_release_deployment(&data));
    (night, data, env)
}

/// THE NIGHTLY GATE gates origin/master's live half alone, full, and a green night files nothing.
#[test]
fn nightly_gates_master_whole_and_files_nothing_when_green() {
    let (night, data, env) = a_night("green");
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    night.master_moves(&[("a.txt", "a\n")]);
    let master = night.origin_master();
    let out = night.train(&["nightly"], &env);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(
        night.runs(),
        [format!("--nightly --only-live {master}")],
        "the live half of master, nightly; the tree half runs on GitHub"
    );
    assert!(nightly_todos_in(&data, "events-ops").is_empty());
}

/// A red night files one todo naming the failing steps on
/// the upkeep chain and on no other (THE ROUTING BOUNDARY), a second red night leaves it, and the
/// green night after completes it.
#[test]
fn nightly_red_files_one_todo_that_the_green_night_closes() {
    let (night, data, env) = a_night("red");
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    night.master_moves(&[("broken", "x\n"), ("broken-live", "x\n")]); // the tree half never reads `broken`
    let out = night.train(&["nightly"], &env);
    assert!(!out.status.success(), "a red night fails");
    assert_eq!(
        night.runs().len(),
        1,
        "the live half ran, and the tree half did not"
    );
    let filed = nightly_todos_in(&data, "events-ops");
    assert_eq!(
        filed.keys().cloned().collect::<BTreeSet<_>>(),
        BTreeSet::from(["nightly".to_owned()])
    );
    assert!(
        text(&out.stderr).contains("filed todo:ops/nightly"),
        "{}",
        text(&out.stderr)
    );
    let evidence = format!(
        ".git/train/logs/evidence/stub-{}",
        &night.origin_master()[..12]
    );
    let detail = filed.values().cloned().collect::<String>();
    assert!(
        detail.contains("`pages: a *starred* #scene`") && detail.contains(&format!("`{evidence}`")),
        "the todo names the red scene and the evidence's path, and files as markup: {detail}"
    );
    assert!(
        !detail.contains("the page said"),
        "and never the assertion: {detail}"
    );
    for other in ["events", "roadmap"] {
        assert!(
            nightly_todos_in(&data, other).is_empty(),
            "nothing on {other}"
        );
    }
    let again = night.train(&["nightly"], &env);
    assert!(!again.status.success());
    assert!(
        !text(&again.stderr).contains("todo:ops/nightly"),
        "the same red writes nothing: {}",
        text(&again.stderr)
    );
    night.master_drops("broken-live");
    let mended = night.train(&["nightly"], &env);
    assert!(mended.status.success(), "{}", text(&mended.stderr));
    assert!(
        text(&mended.stderr).contains("completed todo:ops/nightly"),
        "{}",
        text(&mended.stderr)
    );
}

/// With no `[upkeep]`, a red night files nothing anywhere, says so, and still fails.
#[test]
fn nightly_files_nothing_without_an_upkeep_chain() {
    let (night, data, env) = a_night("upkeep");
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let instance = data.join("instance.toml");
    let file = std::fs::read_to_string(&instance).expect("the instance");
    std::fs::write(&instance, file.replace("[upkeep]\nchain = \"ops\"\n", "")).expect("rewritten");
    night.master_moves(&[("broken-live", "x\n")]);
    let unfiled = night.train(&["nightly"], &env);
    assert!(
        !unfiled.status.success(),
        "a red night fails with nowhere to file"
    );
    assert!(
        text(&unfiled.stderr).contains("names no [upkeep] chain, so no todo is filed"),
        "{}",
        text(&unfiled.stderr)
    );
    for chain in ["events", "roadmap", "events-ops"] {
        assert!(
            nightly_todos_in(&data, chain).is_empty(),
            "nothing on {chain}"
        );
    }
}

/// The nightly waits for a running train's lock instead of refusing: the witness that the lock is
/// real.
#[test]
fn nightly_waits_for_a_running_train() {
    let (night, _data, env) = a_night("waits");
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    night.master_moves(&[("a.txt", "a\n")]);
    let state = night.work().join(".git/train");
    std::fs::create_dir_all(&state).expect("the train's state");
    write(&night.work(), ".git/train/lock.holder", "nightly, pid 1\n");
    let (up, release) = (night.scratch.join("up"), night.scratch.join("release"));
    let mut holder = Command::new("flock")
        .arg(state.join("lock"))
        .args([
            "sh",
            "-c",
            "echo up >\"$1\"; until [ -e \"$2\" ]; do sleep 0.1; done",
            "sh",
        ])
        .arg(&up)
        .arg(&release)
        .spawn()
        .expect("flock runs");
    let begun = std::time::Instant::now();
    while !up.exists() {
        assert!(
            begun.elapsed().as_secs() < 60,
            "the holder never took the lock"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let mut nightly = night
        .command(&["nightly"], &env)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("train.sh starts");
    let mut stderr = std::io::BufReader::new(nightly.stderr.take().expect("its stderr"));
    let mut printed = String::new();
    while !printed.contains("the nightly gate waits for it") {
        let mut line = String::new();
        let read = std::io::BufRead::read_line(&mut stderr, &mut line).expect("stderr reads");
        assert!(read > 0, "the nightly ended without waiting: {printed}");
        printed.push_str(&line);
    }
    std::fs::write(&release, "").expect("the holder lets the lock go");
    holder.wait().expect("the holder ends");
    std::io::Read::read_to_string(&mut stderr, &mut printed).expect("stderr reads");
    let out = nightly.wait().expect("the nightly ends");
    assert!(out.success(), "{printed}");
    assert_eq!(night.runs().len(), 1);
}

/// The release plan beside the store, changed, is a push of its own: `releases.toml` reaches origin
/// as the objects do.
#[test]
fn roadmap_push_carries_the_plan_beside_the_store() {
    let scratch = Scratch::new("train-roadmap-push-declarations");
    let data = scratch.join("data");
    std::fs::create_dir_all(&data).expect("a data root");
    let instance = a_release_deployment(&data);
    let env = release_env(&instance);
    let roadmap = data.join("roadmap");
    let releases = std::fs::read_to_string(roadmap.join("releases.toml")).expect("a plan");
    write(&roadmap, "releases.toml", &format!("{releases}# edited\n"));
    let out = isolated(Command::new(repo().join("scripts/roadmap-push.sh")))
        .arg(&roadmap)
        .args(["master", "."])
        .envs(env.iter().map(|(k, v)| (*k, v.as_str())))
        .env("SUZATARY_BIN", drawing(&data))
        .output()
        .expect("roadmap-push.sh runs");
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(
        roadmap_origin(&data, &["show", "master:releases.toml"]).ends_with("# edited"),
        "the plan's edit is pushed"
    );
}

/// A store that lives in a directory of a branch other than `master` is joined and pushed there:
/// its objects and pictures reach that branch under the directory, and nothing reaches `master`.
#[test]
fn roadmap_push_carries_a_store_in_a_directory_of_another_branch() {
    let scratch = Scratch::new("train-roadmap-push-branch");
    let data = scratch.join("data");
    std::fs::create_dir_all(&data).expect("a data root");
    let instance = a_release_deployment(&data);
    let env = release_env(&instance);
    let library = data.join("library");
    run_git(
        &data,
        &["init", "-q", "--bare", "-b", "roadmap-data", "library.git"],
    );
    run_git(&data, &["clone", "-q", "library.git", "library"]);
    run_git(&library, &["checkout", "-q", "-B", "roadmap-data"]);
    std::fs::create_dir_all(library.join("roadmap")).expect("the store's directory");
    let unpacked = Command::new("sh")
        .args(["-c", "git -C \"$1\" archive HEAD | tar -x -C \"$2\"", "sh"])
        .arg(data.join("roadmap"))
        .arg(library.join("roadmap"))
        .output()
        .expect("tar runs");
    assert!(unpacked.status.success(), "{}", text(&unpacked.stderr));
    run_git(&library, &["add", "-A"]);
    run_git(
        &library,
        &["commit", "-q", "-m", "The library's roadmap begins"],
    );
    run_git(&library, &["push", "-q", "-u", "origin", "roadmap-data"]);
    let store = library.join("roadmap");
    let recorded = Command::new(drawing(&data))
        .args(["prodrome", "record", "--store"])
        .arg(&store)
        .envs(env.iter().map(|(k, v)| (*k, v.as_str())))
        .output()
        .expect("the binary runs");
    assert!(recorded.status.success(), "{}", text(&recorded.stderr));
    let at = prodrome_data::literal::Datetime::new(2026, 9, 2, 9, 0, 0, 0).expect("an instant");
    suzatary_record::record::open(&store, prodrome_data::policy::Untrusted::none())
        .append(suzatary_record::record::stored(
            prodrome_todo::event::mk_completed("bravo", at, "ada", "").expect("an event"),
        ))
        .expect("appended in the directory");
    let held = |at: &str| run_git(&data.join("library.git"), &["ls-tree", "--name-only", at]);
    let before = held("roadmap-data:roadmap/objects").lines().count();
    let out = isolated(Command::new(repo().join("scripts/roadmap-push.sh")))
        .arg(&library)
        .args(["roadmap-data", "roadmap"])
        .envs(env.iter().map(|(k, v)| (*k, v.as_str())))
        .env("SUZATARY_BIN", drawing(&data))
        .output()
        .expect("roadmap-push.sh runs");
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(
        held("roadmap-data:roadmap/objects").lines().count(),
        before + 1,
        "the new object reaches the branch under the directory"
    );
    assert_eq!(held("roadmap-data"), "roadmap", "nothing lands beside it");
    assert_eq!(
        run_git(
            &data.join("library.git"),
            &["for-each-ref", "--format=%(refname:short)"]
        ),
        "roadmap-data",
        "no other branch is made"
    );
}
