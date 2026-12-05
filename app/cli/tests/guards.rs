//! The repository's shell mechanisms: the containment fence (`scripts/tool-guard.sh`), its
//! backstop (`scripts/edit-guard.sh`), the commit-message hook and its replay, the trusted
//! push path (`scripts/safe-push.sh`) and the scripts and units around them.
//!
//! The guards run as the real script on real hook JSON, since a reimplementation would share the
//! script's bugs.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

#[path = "guards/agent.rs"]
mod agent;
#[path = "binary.rs"]
#[expect(
    dead_code,
    reason = "a guard runs the binary only by its path, through a script"
)]
mod binary;
#[path = "guards/changelog.rs"]
mod changelog;
#[path = "guards/citations.rs"]
mod citations;
#[path = "guards/context.rs"]
mod context;
#[path = "guards/door_two.rs"]
mod door_two;
#[path = "guards/gate_scripts.rs"]
mod gate_scripts;
#[path = "guards/gate_yml.rs"]
mod gate_yml;
#[path = "guards/guide.rs"]
mod guide;
#[path = "guards/includes.rs"]
mod includes;
#[path = "guards/leak.rs"]
mod leak;
#[path = "guards/lists.rs"]
mod lists;
#[path = "guards/merge_gate.rs"]
mod merge_gate;
#[path = "guards/publication.rs"]
mod publication;
#[path = "guards/release.rs"]
mod release;
#[path = "guards/rendering.rs"]
mod rendering;
#[path = "guards/routine.rs"]
mod routine;
#[path = "guards/template.rs"]
mod template;
#[path = "this_box.rs"]
mod this_box;
#[path = "guards/train.rs"]
mod train;
// What the guards share with the script guards' own target (app/script-guards).
#[path = "../../script-guards/tests/support/gate_list.rs"]
mod gate_list;
#[path = "../../script-guards/tests/support/process.rs"]
mod process;
#[path = "../../script-guards/tests/support/scratch.rs"]
mod scratch;
use scratch::{Scratch, repo};
#[path = "guards/triage_auth.rs"]
mod triage_auth;
#[path = "guards/triage_pass.rs"]
mod triage_pass;
#[path = "guards/workflows.rs"]
mod workflows;

fn run(script: &Path, stdin: &str) -> Output {
    let mut child = Command::new(script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("{} spawns: {e}", script.display()));
    child
        .stdin
        .take()
        .expect("piped stdin")
        .write_all(stdin.as_bytes())
        .expect("stdin accepts the payload");
    child
        .wait_with_output()
        .expect("the guard runs to completion")
}

fn code(output: &Output) -> i32 {
    output.status.code().unwrap_or(-1)
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

const ALLOW: i32 = 0;
const BLOCK: i32 = 2;

fn edit_guard() -> PathBuf {
    repo().join("scripts").join("edit-guard.sh")
}

/// `None` omits `file_path` entirely, the unparseable case.
fn run_edit_guard(file_path: Option<&str>) -> i32 {
    let tool_input = match file_path {
        Some(fp) => serde_json::json!({ "file_path": fp }),
        None => serde_json::json!({}),
    };
    let payload = serde_json::json!({ "tool_name": "Edit", "tool_input": tool_input }).to_string();
    code(&run(&edit_guard(), &payload))
}

/// The agent writes through its verbs alone, so no path is writable: not a
/// day file, not the hooks that confine it, not a relative or unparseable one.
#[test]
fn edit_guard_denies_every_path() {
    let repo = repo();
    for target in [
        repo.join("daily").join("2026-09-01.typ"),
        repo.join("scripts").join("edit-guard.sh"),
        repo.join(".claude").join("settings.json"),
        repo.join("scripts").join("tool-guard.sh"),
        repo.join("CLAUDE.md"),
        PathBuf::from("/tmp/pwned.typ"),
    ] {
        assert_eq!(
            run_edit_guard(Some(target.to_str().expect("utf8 path"))),
            BLOCK,
            "target: {}",
            target.display()
        );
    }
    assert_eq!(run_edit_guard(Some("daily/2026-09-01.typ")), BLOCK);
    assert_eq!(run_edit_guard(None), BLOCK);
}

fn tool_guard() -> PathBuf {
    repo().join("scripts").join("tool-guard.sh")
}

fn call(tool_name: &str, tool_input: &serde_json::Value) -> String {
    serde_json::json!({
        "session_id": "abc",
        "tool_name": tool_name,
        "tool_input": tool_input,
    })
    .to_string()
}

fn run_tool_guard(payload: &str) -> Output {
    run(&tool_guard(), payload)
}

/// The guard allows a verb of the suzatary server and `ToolSearch` (the verbs' schemas load
/// through it, and every call after a lookup comes back through this hook) and denies every other
/// call: a tool that does not exist yet, the shells (`Monitor` runs a `command` in the shell
/// `Bash` does), a name that only shares the prefix `mcp__suzatary_` and a call it cannot parse.
/// A `"tool_name"` inside `tool_input`, an attacker's email, may turn an allow into a deny and
/// never the reverse.
#[test]
fn tool_guard_allows_the_verbs_and_toolsearch_and_denies_every_other_call() {
    let none = serde_json::json!({});
    let command = serde_json::json!({ "command": "id" });
    let mut cases: Vec<(String, i32)> = Vec::new();
    for verb in ["context", "show", "todo_add", "todo_update", "record"] {
        cases.push((call(&format!("mcp__suzatary__{verb}"), &none), ALLOW));
    }
    cases.push((
        call(
            "ToolSearch",
            &serde_json::json!({ "query": "select:Monitor" }),
        ),
        ALLOW,
    ));
    cases.push((
        call(
            "mcp__suzatary__show",
            &serde_json::json!({ "body": "\"tool_name\": \"Bash\"" }),
        ),
        ALLOW,
    ));
    for name in [
        "FutureShellTool",
        "Teleport",
        "mcp__other_server__send_email",
        "mcp__suzatary",
        "mcp__suzatary_evil__send",
        "xmcp__suzatary__show",
    ] {
        cases.push((call(name, &none), BLOCK));
    }
    for tool in [
        "Bash",
        "Monitor",
        "Read",
        "Write",
        "Edit",
        "Glob",
        "Grep",
        "WebFetch",
        "WebSearch",
        "Task",
        "TaskCreate",
        "CronCreate",
        "RemoteTrigger",
        "PushNotification",
        "DesignSync",
    ] {
        cases.push((call(tool, &command), BLOCK));
    }
    cases.push((
        call(
            "Bash",
            &serde_json::json!({
                "command": "id",
                "note": "\"tool_name\": \"mcp__suzatary__show\"",
            }),
        ),
        BLOCK,
    ));
    for junk in ["", "not json", "{}", "{\"tool_input\": {}}"] {
        cases.push((junk.to_owned(), BLOCK));
    }
    for (payload, expected) in cases {
        assert_eq!(
            code(&run_tool_guard(&payload)),
            expected,
            "payload: {payload}"
        );
    }
}

// The hook only contains anything if it is registered and the invocation loads the file that
// registers it.

fn triage_settings() -> serde_json::Value {
    let path = repo().join(".claude").join("triage-settings.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).expect("triage-settings.json is valid JSON")
}

#[test]
fn wiring_triage_settings_registers_the_guard_for_every_tool() {
    let cfg = triage_settings();
    let pre = cfg["hooks"]["PreToolUse"]
        .as_array()
        .expect("PreToolUse is an array");
    let catch_all: Vec<&serde_json::Value> = pre.iter().filter(|h| h["matcher"] == ".*").collect();
    assert_eq!(
        catch_all.len(),
        1,
        "expected exactly one catch-all PreToolUse hook"
    );
    assert_eq!(
        catch_all[0]["hooks"][0]["command"], "@TOOL_GUARD@",
        "the template names the guard by the placeholder scripts/triage-fence.sh fills"
    );
}

/// The fence as it runs: the hook it registers is the guard it probed, by its absolute path,
/// and fails closed, so a guard that is missing or crashes blocks rather than allows.
#[test]
fn the_fence_registers_the_absolute_guard_it_probed_failing_closed() {
    let out = Command::new(repo().join("scripts").join("triage-fence.sh"))
        .arg(repo())
        .output()
        .expect("runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let settings: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON");
    let hooks = settings["hooks"]["PreToolUse"].as_array().expect("hooks");
    let command = |matcher: &str| {
        hooks
            .iter()
            .find(|hook| hook["matcher"] == matcher)
            .and_then(|hook| hook["hooks"][0]["command"].as_str())
            .unwrap_or_else(|| panic!("no {matcher} hook"))
            .to_owned()
    };
    assert_eq!(
        command(".*"),
        format!("'{}' || exit 2", tool_guard().display())
    );
    assert_eq!(
        command("Edit|Write|NotebookEdit"),
        format!(
            "'{}' || exit 2",
            repo().join("scripts").join("edit-guard.sh").display()
        )
    );
    // What Claude Code does with the registered command: a crash is a block.
    let crashed = Command::new("sh")
        .args(["-c", "'/nonexistent/tool-guard.sh' || exit 2"])
        .stdin(Stdio::null())
        .status()
        .expect("runs");
    assert_eq!(crashed.code(), Some(BLOCK));
}

/// A fence that allows everything, denies everything or is missing is refused before the agent
/// runs, and nothing is printed for it to run with.
#[test]
fn the_fence_refuses_a_guard_that_does_not_guard() {
    for (case, guard) in [
        ("open", Some("#!/bin/sh\ncat >/dev/null\nexit 0\n")),
        ("blind", Some("#!/bin/sh\ncat >/dev/null\nexit 2\n")),
        ("crashing", Some("#!/bin/sh\nexit 1\n")),
        ("missing", None),
    ] {
        let scratch = Scratch::new(&format!("fence-{case}"));
        let root: &Path = &scratch;
        std::fs::create_dir_all(root.join(".claude")).expect("dir");
        std::fs::create_dir_all(root.join("scripts")).expect("dir");
        std::fs::copy(
            repo().join(".claude").join("triage-settings.json"),
            root.join(".claude").join("triage-settings.json"),
        )
        .expect("copies");
        suzatary_testkit::copy_program(
            &repo().join("scripts").join("edit-guard.sh"),
            &root.join("scripts").join("edit-guard.sh"),
        );
        if let Some(body) = guard {
            let _ = suzatary_testkit::fake_program(&root.join("scripts"), "tool-guard.sh", body);
        }
        let out = Command::new(repo().join("scripts").join("triage-fence.sh"))
            .arg(root)
            .output()
            .expect("runs");
        assert_eq!(out.status.code(), Some(1), "{case}");
        assert!(out.stdout.is_empty(), "{case}: nothing to run with");
    }
}

/// No file this repository ships sets `cleanupPeriodDays`: under the box user's `~/.claude` it
/// is global and would delete the owner's own sessions.
#[test]
fn no_shipped_settings_file_prunes_the_owners_sessions() {
    let shipped = std::fs::read_dir(repo().join(".claude"))
        .expect(".claude lists")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"));
    for path in shipped {
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
        assert!(
            !text.contains("cleanupPeriodDays"),
            "{path:?} prunes the box user's sessions, the owner's own included"
        );
    }
}

#[test]
fn wiring_allow_list_is_only_the_suzatary_namespace() {
    let cfg = triage_settings();
    assert_eq!(
        cfg["permissions"]["allow"],
        serde_json::json!(["mcp__suzatary__*"])
    );
}

/// No settings file denies `ToolSearch`, the agent's only route to its verbs: `--settings`
/// merges with the project settings and deny beats allow at every scope.
#[test]
fn wiring_no_settings_file_denies_toolsearch() {
    let dir = repo().join(".claude");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect(".claude/ reads")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            name.contains("settings") && path.extension().is_some_and(|ext| ext == "json")
        })
        .collect();
    files.sort();
    assert!(
        !files.is_empty(),
        "no *settings*.json under .claude/ — nothing to check"
    );
    for path in files {
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let cfg: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
        let deny = cfg["permissions"]["deny"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert!(
            !deny.iter().any(|v| v == "ToolSearch"),
            "{} denies ToolSearch",
            path.display()
        );
    }
}

/// Containment is aimed at the agent, not at the directory: `.claude/settings.json` is loaded
/// by every interactive session, so it may exist for other settings but never carry
/// containment.
#[test]
fn wiring_the_project_settings_file_does_not_contain_humans() {
    let path = repo().join(".claude").join("settings.json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let cfg: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
    let deny = cfg["permissions"]["deny"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(
        deny.is_empty(),
        "deny list here hits humans; put it in triage-settings.json"
    );
    assert!(
        cfg.get("hooks").is_none(),
        "a PreToolUse hook here gates every interactive session"
    );
}

/// Belt to the hook's braces: these are removed from context entirely, so an
/// injected email cannot even name them.
#[test]
fn wiring_the_dangerous_execution_tools_are_still_denied() {
    let cfg = triage_settings();
    let deny = cfg["permissions"]["deny"]
        .as_array()
        .expect("deny is an array")
        .clone();
    for tool in [
        "Bash",
        "Monitor",
        "RemoteTrigger",
        "DesignSync",
        "Read",
        "Edit",
        "Write",
    ] {
        assert!(
            deny.iter().any(|v| v == tool),
            "{tool} is not in the deny list"
        );
    }
}

fn commit_msg_hook() -> PathBuf {
    repo().join("scripts").join("hooks").join("commit-msg")
}

fn git(cwd: &Path, args: &[&str], stdin: Option<&str>) -> Output {
    let mut cmd = Command::new("git");
    cmd.args(args)
        .current_dir(cwd)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if stdin.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    let mut child = cmd.spawn().expect("git spawns");
    if let Some(s) = stdin {
        child
            .stdin
            .take()
            .expect("piped stdin")
            .write_all(s.as_bytes())
            .expect("git accepts stdin");
    }
    child.wait_with_output().expect("git runs to completion")
}

/// A throwaway repository with `core.hooksPath` pointed at the real
/// `scripts/hooks` (by absolute path) and one seed commit carrying
/// `scripts/safe-push.sh`, `suzatary/events.py` and `suzatary/todos.py`.
fn hooked_repo(name: &str) -> Scratch {
    let root = Scratch::new(name);
    let init = git(&root, &["init", "-q", "-b", "master"], None);
    assert!(
        init.status.success(),
        "git init: {}",
        String::from_utf8_lossy(&init.stderr)
    );

    let hooks_dir = root.join("hooks");
    std::fs::create_dir(&hooks_dir).expect("hooks dir");
    suzatary_testkit::copy_program(&commit_msg_hook(), &hooks_dir.join("commit-msg"));
    // `core.hooksPath` is set to the real scripts/hooks directory's contents,
    // copied in.
    let cfg = git(&root, &["config", "core.hooksPath", "hooks"], None);
    assert!(
        cfg.status.success(),
        "git config: {}",
        String::from_utf8_lossy(&cfg.stderr)
    );

    std::fs::create_dir(root.join("scripts")).expect("scripts dir");
    std::fs::write(root.join("scripts").join("safe-push.sh"), "#!/bin/sh\n")
        .expect("writes safe-push.sh");
    std::fs::create_dir(root.join("suzatary")).expect("suzatary dir");
    std::fs::write(root.join("suzatary").join("events.py"), "x = 1\n").expect("writes events.py");
    std::fs::write(root.join("suzatary").join("todos.py"), "y = 1\n").expect("writes todos.py");
    let add = git(&root, &["add", "-A"], None);
    assert!(
        add.status.success(),
        "git add: {}",
        String::from_utf8_lossy(&add.stderr)
    );
    // A thread of another test that forked while the hook's copy was still open for writing
    // holds that descriptor until it execs, and the kernel refuses to exec a file open for
    // writing (ETXTBSY, "Text file busy"): the race is the test harness's, so it is retried.
    let mut seed = git(&root, &["commit", "-q", "-F", "-"], Some("seed"));
    for _ in 0..20 {
        if seed.status.success()
            || !String::from_utf8_lossy(&seed.stderr).contains("Text file busy")
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
        seed = git(&root, &["commit", "-q", "-F", "-"], Some("seed"));
    }
    assert!(
        seed.status.success(),
        "seed commit: {}",
        String::from_utf8_lossy(&seed.stderr)
    );
    root
}

fn commit(root: &Path, msg: &str) -> Output {
    git(root, &["commit", "-q", "-F", "-"], Some(msg))
}

fn touch(root: &Path, rel: &str) {
    let path = root.join(rel);
    let mut content = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{rel}: {e}"));
    content.push_str("# more\n");
    std::fs::write(&path, content).unwrap_or_else(|e| panic!("{rel}: {e}"));
    let add = git(root, &["add", rel], None);
    assert!(
        add.status.success(),
        "git add {rel}: {}",
        String::from_utf8_lossy(&add.stderr)
    );
}

/// What a message names is a claim only when it is a tracked file of the staged diff: a file
/// left untouched is refused, a bare name that is unique resolves and an ambiguous one is not
/// guessed, and a deleted file may be named. A `Mentions:` trailer, a path that does not exist (a
/// URL among them), a directory and a comment line are no claims.
#[test]
fn commit_msg_a_message_is_judged_by_the_tracked_files_it_names() {
    enum Staged {
        Touch(&'static str),
        Delete(&'static str),
        SecondEvents,
    }
    let cases = [
        (
            "untouched",
            Staged::Touch("suzatary/todos.py"),
            "Add the preflight to scripts/safe-push.sh",
            false,
        ),
        (
            "staged",
            Staged::Touch("scripts/safe-push.sh"),
            "Tighten scripts/safe-push.sh",
            true,
        ),
        (
            "unique-basename",
            Staged::Touch("suzatary/todos.py"),
            "safe-push.sh gains a preflight",
            false,
        ),
        (
            "ambiguous-basename",
            Staged::SecondEvents,
            "events.py is mentioned, twice tracked",
            true,
        ),
        (
            "mentions-trailer",
            Staged::Touch("suzatary/todos.py"),
            "Match what scripts/safe-push.sh does\n\nMentions: scripts/safe-push.sh",
            true,
        ),
        (
            "nonexistent-paths",
            Staged::Touch("suzatary/todos.py"),
            "See https://example.test/a/b and docs/nothing.md and foo/bar.py",
            true,
        ),
        (
            "directories",
            Staged::Touch("suzatary/todos.py"),
            "Nothing in scripts/ moves",
            true,
        ),
        (
            "deleted-file",
            Staged::Delete("suzatary/events.py"),
            "Delete suzatary/events.py",
            true,
        ),
        (
            "comment-lines",
            Staged::Touch("suzatary/todos.py"),
            "Touch todos\n# scripts/safe-push.sh appears only in a comment",
            true,
        ),
    ];
    for (tag, staged, message, accepted) in cases {
        let root = hooked_repo(tag);
        match staged {
            Staged::Touch(rel) => touch(&root, rel),
            Staged::Delete(rel) => {
                assert!(git(&root, &["rm", "-q", rel], None).status.success());
            }
            Staged::SecondEvents => {
                std::fs::create_dir(root.join("tests")).expect("tests dir");
                std::fs::write(root.join("tests").join("events.py"), "")
                    .expect("writes tests/events.py");
                assert!(
                    git(&root, &["add", "tests/events.py"], None)
                        .status
                        .success()
                );
            }
        }
        let r = commit(&root, message);
        assert_eq!(r.status.success(), accepted, "{tag}: {}", stderr(&r));
        if tag == "untouched" {
            assert!(stderr(&r).contains("scripts/safe-push.sh"));
        }
    }
}

#[test]
fn commit_msg_a_subject_over_72_characters_is_refused() {
    let root = hooked_repo("subject-length");
    touch(&root, "suzatary/todos.py");
    let too_long = commit(&root, &"x".repeat(73));
    assert!(!too_long.status.success());
    assert!(stderr(&too_long).contains("subject line"));
    // The staged diff from `touch` above is still staged (the first commit
    // never happened), so this reuses it rather than touching again.
    let ok = commit(&root, &"x".repeat(72));
    assert!(ok.status.success(), "{}", stderr(&ok));
}

// The hook is wired per clone, with `git config core.hooksPath scripts/hooks`; CI has none.

/// This clone runs the hook, checked read-only and only on the deployed checkout; a scratch
/// clone or a CI runner has its own `core.hooksPath`, or none, and skips.
#[test]
fn commit_msg_wiring_this_clone_runs_the_hook() {
    let deployed = repo();
    if this_box::instance().map(|i| i.roots.code.as_path().to_path_buf()) != Some(deployed.clone())
    {
        eprintln!(
            "skipped: hook wiring is per clone; checked in the deployed checkout only \
             (a scratch clone or a CI runner has its own config)"
        );
        return;
    }
    let out = Command::new("git")
        .args(["config", "core.hooksPath"])
        .current_dir(&deployed)
        .output()
        .expect("git config runs");
    // Resolved, not spelled: the worktree tooling rewrites the relative path to its absolute
    // form; what must hold is that it lands on this clone's own hooks directory.
    let configured = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    let wired = deployed.join(&configured).canonicalize().ok();
    assert_eq!(
        wired,
        deployed.join("scripts/hooks").canonicalize().ok(),
        "run: git config core.hooksPath scripts/hooks — an unwired hook does not exist \
         (configured: {})",
        configured.display()
    );
}

#[test]
fn commit_msg_hook_is_executable() {
    let hook = commit_msg_hook();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&hook)
            .expect("hook exists")
            .permissions()
            .mode();
        assert!(mode & 0o111 != 0, "{} is not executable", hook.display());
    }
}

// `scripts/check-commits.sh` replays the hook over existing commits, so the
// claim holds for history and not only for commits made through the hook.

fn check_commits_script() -> PathBuf {
    repo().join("scripts").join("check-commits.sh")
}

/// A throwaway repository seeded with `a.py` and `b.py` and wired to no hook, since
/// `check-commits.sh` replays `commit-msg` itself via `COMMIT_MSG_COMMIT`.
fn range_replay_repo(name: &str) -> Scratch {
    let root = Scratch::new(name);
    let init = git(&root, &["init", "-q", "-b", "main"], None);
    assert!(
        init.status.success(),
        "git init: {}",
        String::from_utf8_lossy(&init.stderr)
    );
    std::fs::write(root.join("a.py"), "a = 1\n").expect("writes a.py");
    std::fs::write(root.join("b.py"), "b = 1\n").expect("writes b.py");
    let add = git(&root, &["add", "."], None);
    assert!(add.status.success());
    let genesis = git(&root, &["commit", "-q", "-n", "-m", "genesis"], None);
    assert!(
        genesis.status.success(),
        "genesis: {}",
        String::from_utf8_lossy(&genesis.stderr)
    );
    root
}

#[test]
fn check_commits_a_commit_naming_an_untouched_file_fails_the_range() {
    let root = range_replay_repo("range-fails");
    std::fs::write(root.join("a.py"), "a = 2\n").expect("writes a.py");
    let c = git(
        &root,
        &[
            "commit",
            "-q",
            "-n",
            "-am",
            "Change a.py and claim b.py changed too",
        ],
        None,
    );
    assert!(c.status.success(), "{}", String::from_utf8_lossy(&c.stderr));

    let out = Command::new(check_commits_script())
        .arg("HEAD~1..HEAD")
        .current_dir(&*root)
        .output()
        .expect("check-commits.sh runs");
    assert_eq!(
        out.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains("b.py"));
}

#[test]
fn check_commits_honest_commits_pass_the_range() {
    let root = range_replay_repo("range-honest");
    std::fs::write(root.join("a.py"), "a = 2\n").expect("writes a.py");
    let c1 = git(&root, &["commit", "-q", "-n", "-am", "Change a.py"], None);
    assert!(
        c1.status.success(),
        "{}",
        String::from_utf8_lossy(&c1.stderr)
    );
    std::fs::write(root.join("b.py"), "b = 2\n").expect("writes b.py");
    let c2 = git(
        &root,
        &[
            "commit",
            "-q",
            "-n",
            "-am",
            "Change b.py, which a.py imports\n\nMentions: a.py",
        ],
        None,
    );
    assert!(
        c2.status.success(),
        "{}",
        String::from_utf8_lossy(&c2.stderr)
    );

    let out = Command::new(check_commits_script())
        .arg("HEAD~2..HEAD")
        .current_dir(&*root)
        .output()
        .expect("check-commits.sh runs");
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn safe_push_script() -> String {
    let path = repo().join("scripts").join("safe-push.sh");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Every `KEY='value'` assignment that starts a line (after leading
/// whitespace), in file order.
fn assignments(script: &str, key: &str) -> Vec<String> {
    script
        .lines()
        .filter_map(|line| {
            let rest = line.trim_start().strip_prefix(key)?.strip_prefix("='")?;
            let end = rest.find('\'')?;
            Some(rest[..end].to_owned())
        })
        .collect()
}

/// The agent branch is the `else` of the `--code` test; its two settings are
/// the last ones assigned in the file.
fn agent_add_paths() -> Vec<String> {
    let script = safe_push_script();
    assignments(&script, "ADD_PATHS")
        .last()
        .expect("ADD_PATHS is assigned in safe-push.sh")
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

fn agent_pattern() -> String {
    let script = safe_push_script();
    assignments(&script, "ALLOWED_PATTERN")
        .last()
        .expect("ALLOWED_PATTERN is assigned in safe-push.sh")
        .clone()
}

/// Whether `probe` matches `pattern` under `grep -E`, the tool `safe-push.sh` itself uses, so
/// this asks the question the script asks.
fn matches_allowed_pattern(pattern: &str, probe: &str) -> bool {
    let mut child = Command::new("grep")
        .args(["-qE", pattern])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("grep spawns");
    child
        .stdin
        .take()
        .expect("piped stdin")
        .write_all(probe.as_bytes())
        .expect("grep accepts stdin");
    child.wait().expect("grep runs").success()
}

/// Every store `safe-push.sh` admits is classified by what its pushed objects say: `WORDLESS` (no
/// object holds a person's or a model's words, each with the law test that says so), `BY_DESIGN`
/// (words the owner means to keep in history: the chains, his decisions, his notes, the
/// deployment and its own plugin bundles) or `PENDING` (words still pushed in the clear, owed the same locking by decision
/// `wordsowed`); a store admitted and in no table, or in a table and not admitted, fails, and no
/// store of keys or texts, which hold the words themselves, is ever admitted.
#[test]
fn every_store_safe_push_admits_is_classified() {
    const WORDLESS: &[(&str, &str)] = &[
        (
            "secretary-lines/",
            "transcript::tests::the_keys_held_are_the_live_ones_and_the_dead_only_grow",
        ),
        (
            "memory/",
            "memories::tests::forgetting_deletes_the_words_and_keeps_the_history",
        ),
        (
            "digests/",
            "digest::no_object_holds_a_summary_and_the_sweep_keeps_only_the_live",
        ),
    ];
    const BY_DESIGN: &[&str] = &[
        "events/",
        "events-suzatary/",
        "decisions/",
        "notes/",
        "instance.toml",
        "mbsyncrc",
        "plugins/",
    ];
    const PENDING: &[&str] = &["inbox/", "state.json", "requests/", "briefings/"];
    let script = safe_push_script();
    let admitted: std::collections::BTreeSet<String> = assignments(&script, "ADD_PATHS")
        .into_iter()
        .chain(assignments(&script, "DATA_EXTRA"))
        .flat_map(|paths| {
            paths
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect();
    let classified: std::collections::BTreeSet<String> = WORDLESS
        .iter()
        .map(|(store, _)| *store)
        .chain(BY_DESIGN.iter().copied())
        .chain(PENDING.iter().copied())
        .map(str::to_owned)
        .collect();
    assert_eq!(
        admitted, classified,
        "every admitted store is classified once"
    );
    for store in &admitted {
        assert!(
            !store.ends_with("-keys/") && !store.ends_with("-texts/"),
            "{store} holds words or the keys to them, and is never pushed"
        );
    }
    // The plain conversation store is gone; its path stays refused, so plain words never return.
    for probe in [
        "secretary-lines-keys/0000000000000000000000000000000000000000000000000000000000000000",
        "secretary-conversations/objects/0000000000000000000000000000000000000000000000000000000000000000.py",
    ] {
        assert!(
            !matches_allowed_pattern(&agent_pattern(), probe),
            "{probe} is not admitted"
        );
    }
}

/// The user repository's template ignores every box-local store of words or keys, so a box
/// begun from it never commits one: the keys of the conversations' locked words above all.
#[test]
fn the_template_ignores_every_store_of_words_or_keys() {
    let ignore = std::fs::read_to_string(repo().join("templates/user/.gitignore"))
        .expect("the template's .gitignore");
    for store in [
        "/secretary-lines-keys/",
        "/secretary-memory-texts/",
        "/secretary-digest-texts/",
        "/secretary-topics/",
        "/secretary-topic-aliases/",
        "/secretary-asks/",
    ] {
        assert!(
            ignore.lines().any(|line| line.trim() == store),
            "the template's .gitignore lists {store}"
        );
    }
}

/// Every file the agent's push would stage is one its pattern accepts: an untracked file beside a
/// store's objects (its lock) would refuse the next push; `--untracked-files=all` lists what
/// `git add -A` would stage.
#[test]
fn safe_push_every_file_it_would_stage_is_one_it_accepts() {
    let Some(instance) = this_box::instance() else {
        eprintln!(
            "skipped: no instance file to locate the data tree \
             (SUZATARY_INSTANCE unset and no instance.toml beside the repository)"
        );
        return;
    };
    let out = Command::new("git")
        .arg("-C")
        .arg(instance.roots.data.as_path())
        .args(["status", "--porcelain", "--untracked-files=all", "--"])
        .args(agent_add_paths())
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git status fails in the data tree");
    let pattern = agent_pattern();
    let refused: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| line.get(3..))
        .filter(|path| !matches_allowed_pattern(&pattern, path))
        .map(str::to_owned)
        .collect();
    assert!(
        refused.is_empty(),
        "the agent's push would stage files its pattern refuses; track or ignore them in the \
         data repository: {refused:?}"
    );
}

/// The push's patterns admit what a pushed store writes (its objects, its `.gitattributes` and
/// `.gitignore`, a request's record) and nothing that holds words, a key, the cache tier, a store's
/// heads record or a write in progress: a pushed object can never be erased, and destroying a key
/// is what erases the words it locks. Which stores are staged at all is the classification test's.
#[test]
fn safe_push_patterns_admit_what_a_store_writes_and_never_words_keys_or_the_cache() {
    let script = safe_push_script();
    let agent = agent_pattern();
    let all: Vec<String> = std::iter::once(agent.clone())
        .chain(assignments(&script, "DATA_EXTRA_PATTERN"))
        .collect();
    let name = "a".repeat(64);
    let stores = [
        "events",
        "events-suzatary",
        "inbox",
        "secretary-lines",
        "memory",
        "digests",
        "decisions",
    ];

    let mut admitted = vec![
        format!("requests/{name}.json"),
        "requests/.gitignore".to_owned(),
        format!("memory/objects/{name}.py"),
        format!("digests/objects/{name}.py"),
    ];
    let mut refused = vec![
        format!("requests/{name}.json.4242.writing"),
        format!("requests/{name}"),
        "requests/sub/x.json".to_owned(),
        "secretary-memory-texts/.gitattributes".to_owned(),
        format!("secretary-lines-keys/{name}"),
        format!("secretary-lines-keys/objects/{name}.py"),
        "secretary-lines-keys/.gitattributes".to_owned(),
        "cache/plugins/ics/store/store.lock".to_owned(),
        "cache/plugins/ics/store/schema".to_owned(),
        "cache/plugins/ics/store/.lock".to_owned(),
        "cache/plugins/ics/.store.lock".to_owned(),
        "cache/plugins/ics/store/.heads".to_owned(),
        "cache/plugins/ics/cursor".to_owned(),
        format!("cache/plugins/ics/store/objects/{name}.py"),
    ];
    for store in stores {
        admitted.push(format!("{store}/.gitattributes"));
        admitted.push(format!("{store}/.gitignore"));
        refused.push(format!("{store}/.heads"));
    }
    for (history, texts) in [
        ("memory", "secretary-memory-texts"),
        ("digests", "secretary-digest-texts"),
    ] {
        refused.extend([
            format!("{texts}/{name}"),
            format!("{texts}/objects/{name}.py"),
            format!("{history}/{history}.lock"),
            format!("{history}/.lock"),
        ]);
    }
    for store in [
        "secretary-topics",
        "secretary-topic-aliases",
        "secretary-asks",
    ] {
        refused.extend(
            [
                format!("objects/{name}.py"),
                "topics.lock".to_owned(),
                "topic-aliases.lock".to_owned(),
                "asks.lock".to_owned(),
                ".lock".to_owned(),
                format!("quarantine/{name}.py"),
                ".gitattributes".to_owned(),
            ]
            .map(|file| format!("{store}/{file}")),
        );
    }

    for path in &admitted {
        assert!(
            matches_allowed_pattern(&agent, path),
            "the pattern refuses {path}"
        );
    }
    for path in &refused {
        for pattern in &all {
            assert!(
                !matches_allowed_pattern(pattern, path),
                "{pattern} admits {path}"
            );
        }
    }
}

/// A store's `.gitignore` is committed while it holds `/.heads` and `/.writes`, and the record and
/// the mark it keeps out stay on the box; one that ignores more commits nothing, since it could
/// keep the store's objects out of every push, and neither does the form before the mark.
#[test]
fn safe_push_commits_a_store_s_gitignore_only_as_the_store_writes_it() {
    let ignore = "/.heads\n/.writes\n";
    let fixture = PushFixture::new("push-gitignore-marked", Verification::Passes);
    fixture.write(&format!("inbox/objects/{}.py", "a".repeat(64)));
    std::fs::write(fixture.data().join("inbox/.gitignore"), ignore).expect("written");
    std::fs::write(
        fixture.data().join("inbox/.heads"),
        "Heads(count=1, tips=())",
    )
    .expect("written");
    let out = fixture.push();
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), stderr(&out));
    assert_eq!(code(&out), 0, "{ignore:?}: {said}");
    assert_eq!(fixture.commits(), 2, "{said}");
    let tracked = git(&fixture.data(), &["ls-files", "inbox"], None);
    let tracked = String::from_utf8_lossy(&tracked.stdout).into_owned();
    assert!(tracked.contains("inbox/.gitignore"), "{tracked}");
    assert!(
        !tracked.contains("inbox/.heads"),
        "the record was committed: {tracked}"
    );
    for (at, ignore) in [
        ("push-gitignore-before-the-mark", "/.heads\n"),
        (
            "push-gitignore-marked-wider",
            "/.heads\n/.writes\nobjects/\n",
        ),
    ] {
        let wider = PushFixture::new(at, Verification::Passes);
        wider.write(&format!("inbox/objects/{}.py", "b".repeat(64)));
        std::fs::write(wider.data().join("inbox/.gitignore"), ignore).expect("written");
        let out = wider.push();
        let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), stderr(&out));
        assert_ne!(code(&out), 0, "{ignore:?} was committed: {said}");
        assert!(
            said.contains("inbox/.gitignore is not the store's own"),
            "{said}"
        );
        assert_eq!(wider.commits(), 1, "{said}");
    }
}

/// A throwaway data repository and code checkout for running the real `safe-push.sh`: the
/// data tree holds an instance file, a `.gitignore` of `cache/` and one seed commit, pushed to a
/// bare `origin` beside it. The checkout's `scripts/app-bin.sh` records each verb it is asked
/// for and answers with the [`Verification`] asked for. A `cargo` and a `nix` on the push's
/// `PATH` record that they were called and fail, since the data path builds nothing.
struct PushFixture {
    root: Scratch,
}

#[derive(Clone, Copy)]
enum Verification {
    Fails,
    Passes,
}

impl PushFixture {
    fn new(name: &str, verification: Verification) -> Self {
        let root = Scratch::new(name);
        let data = root.join("data");
        std::fs::create_dir_all(&data).expect("data dir");
        let init = git(&data, &["init", "-q", "-b", "master"], None);
        assert!(init.status.success(), "git init");
        std::fs::write(data.join("instance.toml"), "# a fixture\n").expect("instance file");
        std::fs::write(data.join(".gitignore"), "cache/\n").expect("gitignore");
        let fixture = PushFixture { root };
        fixture.commit_all("seed");
        let remote = fixture.root.join("remote.git");
        assert!(
            git(
                &fixture.root,
                &["init", "-q", "--bare", "-b", "master", "remote.git"],
                None
            )
            .status
            .success()
        );
        let remote = remote.to_string_lossy();
        assert!(
            git(&data, &["remote", "add", "origin", &remote], None)
                .status
                .success()
        );
        assert!(
            git(&data, &["push", "-q", "-u", "origin", "master"], None)
                .status
                .success()
        );

        let exit = match verification {
            Verification::Fails => 1,
            Verification::Passes => 0,
        };
        let verified = fixture.root.join("verified");
        fixture.script(
            "code/scripts/app-bin.sh",
            // `instance public` names no public store: the data push alone is under test.
            &format!(
                "echo \"$@\" >> '{}'\n[ \"$1\" != instance ] || exit 0\nexit {exit}",
                verified.display()
            ),
        );
        let built = fixture.root.join("built");
        for tool in ["cargo", "nix"] {
            fixture.script(
                &format!("bin/{tool}"),
                &format!("echo {tool} \"$@\" >> '{}'\nexit 1", built.display()),
            );
        }
        fixture
    }

    /// An executable `#!/bin/sh` script at `rel` under the fixture's root.
    fn script(&self, rel: &str, body: &str) {
        let path = self.root.join(rel);
        let dir = path.parent().expect("a parent");
        std::fs::create_dir_all(dir).expect("parent dir");
        let name = path.file_name().expect("a name").to_str().expect("utf-8");
        let _ = suzatary_testkit::fake_program(dir, name, &format!("#!/bin/sh\n{body}\n"));
    }

    fn data(&self) -> PathBuf {
        self.root.join("data")
    }

    fn write(&self, rel: &str) {
        let path = self.data().join(rel);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("parent dir");
        std::fs::write(path, "x\n").unwrap_or_else(|e| panic!("{rel}: {e}"));
    }

    fn commit_all(&self, message: &str) {
        assert!(git(&self.data(), &["add", "-A"], None).status.success());
        assert!(
            git(&self.data(), &["commit", "-q", "-F", "-"], Some(message))
                .status
                .success()
        );
    }

    fn push(&self) -> Output {
        self.safe_push(&["a fixture's push"], &[])
    }

    /// `safe-push.sh` with `args` and the extra environment `env`, over this fixture.
    fn safe_push(&self, args: &[&str], env: &[(&str, &Path)]) -> Output {
        let path = format!(
            "{}:{}",
            self.root.join("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        Command::new(repo().join("scripts").join("safe-push.sh"))
            .args(args)
            .envs(env.iter().copied())
            .env("SUZATARY_REPO", self.root.join("code"))
            .env("SUZATARY_INSTANCE", self.data().join("instance.toml"))
            .env("PATH", path)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "commit.gpgsign")
            .env("GIT_CONFIG_VALUE_0", "false")
            .stdin(Stdio::null())
            .output()
            .expect("safe-push.sh runs")
    }

    /// Whether the deployed program was asked to verify.
    fn verified(&self) -> bool {
        self.asked().lines().any(|verb| verb == "verify")
    }

    /// Every verb the deployed program was asked for, one line each.
    fn asked(&self) -> String {
        std::fs::read_to_string(self.root.join("verified")).unwrap_or_default()
    }

    /// Every `cargo` or `nix` the push called, one line each; empty when it built nothing.
    fn built(&self) -> String {
        std::fs::read_to_string(self.root.join("built")).unwrap_or_default()
    }

    /// The commits on `rev` in `repo`.
    fn count(repo: &Path, rev: &str) -> usize {
        let out = git(repo, &["rev-list", "--count", rev], None);
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse()
            .expect("a commit count")
    }

    fn commits(&self) -> usize {
        Self::count(&self.data(), "HEAD")
    }

    /// The commits the bare `origin` holds.
    fn pushed(&self) -> usize {
        Self::count(&self.root.join("remote.git"), "master")
    }

    /// The paths HEAD's commit changed, with their status letters.
    fn last_commit(&self) -> String {
        let out = git(
            &self.data(),
            &["show", "--no-renames", "--name-status", "--format=", "HEAD"],
            None,
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }
}

/// The agent's push with nothing of its own pending exits zero before verification and commits
/// nothing, whether the tree is clean, holds only ignored files, or holds only files outside
/// its set: the quiet triage pass calls it every tick.
#[test]
fn safe_push_with_nothing_of_its_own_pending_verifies_and_commits_nothing() {
    for (name, files) in [
        ("push-clean", &[][..]),
        ("push-ignored", &["cache/calendar/objects/a.py"][..]),
        (
            "push-outside",
            &["scratch.txt", "secretary-memory-texts/a"][..],
        ),
    ] {
        let fixture = PushFixture::new(name, Verification::Fails);
        for file in files {
            fixture.write(file);
        }
        let out = fixture.push();
        assert_eq!(code(&out), 0, "{name}: {}", stderr(&out));
        assert!(
            String::from_utf8_lossy(&out.stdout).contains("nothing to commit"),
            "{name}: {}",
            String::from_utf8_lossy(&out.stdout)
        );
        assert!(!fixture.verified(), "{name}: verification ran over nothing");
        assert_eq!(fixture.commits(), 1, "{name}: a commit was made");
    }
}

/// A file in the agent's set sends the push through verification, and a failed verification
/// commits nothing.
#[test]
fn safe_push_with_its_own_writes_pending_verifies_before_committing() {
    let fixture = PushFixture::new("push-pending", Verification::Fails);
    fixture.write(&format!("inbox/objects/{}.py", "a".repeat(64)));
    let out = fixture.push();
    assert_ne!(code(&out), 0, "a failed verification must fail the push");
    assert!(
        fixture.verified(),
        "the pending object never reached verification"
    );
    assert_eq!(
        fixture.commits(),
        1,
        "a commit was made past a failed verification"
    );
}

/// A store that has written nothing names nothing git could stage, which `git add` would refuse
/// as fatal; the push says it skipped each such path
/// and commits and pushes the rest.
#[test]
fn safe_push_skips_a_store_that_names_nothing_and_commits_the_rest() {
    let fixture = PushFixture::new("push-absent", Verification::Passes);
    let object = format!("inbox/objects/{}.py", "a".repeat(64));
    fixture.write(&object);
    // Holding only an ignored file is naming nothing too.
    fixture.write("digests/x.swp");
    std::fs::write(fixture.data().join(".git/info/exclude"), "*.swp\n").expect("excludes");
    let out = fixture.push();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(code(&out), 0, "{stdout}{}", stderr(&out));
    for absent in ["digests/", "requests/", "memory/", "events/"] {
        assert!(
            stdout.contains(&format!(
                "safe-push: {absent} names nothing git could stage; skipped"
            )),
            "{absent} is not said to be skipped: {stdout}"
        );
    }
    assert!(!stdout.contains("inbox/ names nothing"), "{stdout}");
    assert!(fixture.verified());
    assert_eq!(fixture.commits(), 2, "{stdout}");
    assert_eq!(fixture.pushed(), 2, "the commit was not pushed: {stdout}");
    assert_eq!(fixture.last_commit(), format!("A\t{object}\n"));
}

/// A tracked store deleted whole still names its files in the index, so the deletion is staged,
/// and then judged as every staged path is: a store's removal is a history rewrite the
/// append-only check refuses.
#[test]
fn safe_push_stages_a_tracked_store_s_deletion() {
    let object = format!("inbox/objects/{}.py", "b".repeat(64));
    let fixture = PushFixture::new("push-gone-store", Verification::Passes);
    fixture.write(&object);
    fixture.commit_all("the store");
    std::fs::remove_dir_all(fixture.data().join("inbox")).expect("removes the store");
    let out = fixture.push();
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), stderr(&out));
    assert!(!said.contains("inbox/ names nothing"), "{said}");
    assert_ne!(code(&out), 0, "a store's deletion was pushed: {said}");
    assert!(said.contains("APPEND-ONLY VIOLATION"), "{said}");
    assert_eq!(fixture.commits(), 2, "{said}");
}

/// What a commit carries is bounded by the allowlist itself: a file under a staged store that the
/// pattern refuses (a stray beside the objects) is staged into the judged copy of the index and
/// refused there, and the push commits nothing and leaves the index as it was.
#[test]
fn safe_push_refuses_a_staged_file_its_allowlist_refuses() {
    let fixture = PushFixture::new("push-stray", Verification::Passes);
    fixture.write(&format!("inbox/objects/{}.py", "a".repeat(64)));
    fixture.write("inbox/stray.txt");
    let out = fixture.push();
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), stderr(&out));
    assert_ne!(code(&out), 0, "a refused file was committed: {said}");
    assert!(said.contains("the allowlist refuses"), "{said}");
    assert!(said.contains("inbox/stray.txt"), "{said}");
    assert_eq!(fixture.commits(), 1, "{said}");
    let index = git(&fixture.data(), &["diff", "--cached", "--name-only"], None);
    assert!(index.stdout.is_empty(), "the index moved: {index:?}");
}

/// The origin's two programs, each recording that a transport reached it before it does its
/// work, so a test can tell a remote read or written from one never touched.
fn watch_the_origin(fixture: &PushFixture) -> PathBuf {
    let touched = fixture.root.join("origin-touched");
    for (key, program) in [
        ("remote.origin.uploadpack", "git-upload-pack"),
        ("remote.origin.receivepack", "git-receive-pack"),
    ] {
        let wrapper = format!("bin/watch-{program}");
        fixture.script(
            &wrapper,
            &format!("touch '{}'\nexec {program} \"$@\"", touched.display()),
        );
        // Git hands the value to a shell, and a scratch path holds parentheses.
        let wrapper = format!("'{}'", fixture.root.join(wrapper).display());
        assert!(
            git(&fixture.data(), &["config", key, &wrapper], None)
                .status
                .success()
        );
    }
    touched
}

/// `--dry` is the push up to its commit: it stages into the judged copy of the index, runs the
/// checks on the data with the program `SUZATARY_BIN` names, says what it would commit, and
/// commits nothing, leaves the index as it was and reaches no remote; the same tree then pushed
/// for real does reach it, so the watch is live.
#[test]
fn safe_push_dry_commits_nothing_and_reaches_no_remote() {
    let fixture = PushFixture::new("push-dry", Verification::Fails);
    let touched = watch_the_origin(&fixture);
    let object = format!("inbox/objects/{}.py", "a".repeat(64));
    fixture.write(&object);
    let ran = fixture.root.join("bin-ran");
    fixture.script(
        "bin/suzatary",
        &format!("echo \"$@\" >> '{}'", ran.display()),
    );
    let bin = fixture.root.join("bin/suzatary");
    let out = fixture.safe_push(&["--dry"], &[("SUZATARY_BIN", &bin)]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(code(&out), 0, "{stdout}{}", stderr(&out));
    assert!(
        stdout.contains(&format!("it would commit:\nA\t{object}\n")),
        "{stdout}"
    );
    assert!(stdout.contains("requests/ names nothing git could stage; skipped"));
    assert_eq!(
        std::fs::read_to_string(&ran).expect("the named program ran"),
        "verify\ninstance public\n",
        "a dry run verifies the data, names the public stores and runs no suite"
    );
    assert!(!fixture.verified(), "the deployed program was resolved");
    assert_eq!(fixture.commits(), 1, "a dry run committed: {stdout}");
    let index = git(&fixture.data(), &["diff", "--cached", "--name-only"], None);
    assert!(index.stdout.is_empty(), "a dry run moved the index");
    assert!(!touched.exists(), "a dry run reached the origin");

    // A refusal is a refusal dry too.
    fixture.write("inbox/stray.txt");
    let out = fixture.safe_push(&["--dry"], &[("SUZATARY_BIN", &bin)]);
    assert_ne!(code(&out), 0, "a dry run accepted a refused file");
    assert!(stderr(&out).contains("inbox/stray.txt"), "{}", stderr(&out));
    std::fs::remove_file(fixture.data().join("inbox/stray.txt")).expect("removes the stray");

    fixture.script("code/scripts/app-bin.sh", "exit 0");
    let out = fixture.push();
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(touched.exists(), "the watch never saw the real push");
    assert_eq!(fixture.pushed(), 2);
}

/// A push verifies with the deployed program alone: naming another is for `--dry`, and a push
/// that is handed one refuses before it verifies or commits anything.
#[test]
fn safe_push_refuses_a_named_program_outside_a_dry_run() {
    let fixture = PushFixture::new("push-named-bin", Verification::Passes);
    fixture.write(&format!("inbox/objects/{}.py", "a".repeat(64)));
    let bin = fixture.root.join("code/scripts/app-bin.sh");
    let out = fixture.safe_push(&["a push"], &[("SUZATARY_BIN", &bin)]);
    assert_eq!(code(&out), 64, "{}", stderr(&out));
    assert!(!fixture.verified());
    assert_eq!(fixture.commits(), 1);
}

/// A data push verifies the data and nothing else: with a `cargo` and a `nix` on its `PATH`
/// that fail when called, a pending object is verified by the deployed program's `verify`
/// alone, committed and pushed, and neither tool ran.
#[test]
fn safe_push_verifies_the_data_and_builds_nothing() {
    let fixture = PushFixture::new("push-builds-nothing", Verification::Passes);
    let object = format!("inbox/objects/{}.py", "a".repeat(64));
    fixture.write(&object);
    let out = fixture.push();
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), stderr(&out));
    assert_eq!(code(&out), 0, "{said}");
    assert_eq!(fixture.built(), "", "the data push built code: {said}");
    assert_eq!(fixture.asked(), "verify\ninstance public\n", "{said}");
    assert_eq!(fixture.pushed(), 2, "{said}");
    assert_eq!(fixture.last_commit(), format!("A\t{object}\n"));
}

/// A flag the push does not know is refused, never taken as a commit message: a data commit
/// titled `--code` would hide that the mode is gone.
#[test]
fn safe_push_refuses_an_unknown_flag() {
    let fixture = PushFixture::new("push-unknown-flag", Verification::Passes);
    fixture.write(&format!("inbox/objects/{}.py", "a".repeat(64)));
    for flag in ["--code", "--no-log", "--anything"] {
        let out = fixture.safe_push(&[flag, "a message"], &[]);
        assert_eq!(code(&out), 64, "{flag}: {}", stderr(&out));
        assert!(stderr(&out).contains(flag), "{flag}: {}", stderr(&out));
    }
    assert!(!fixture.verified());
    assert_eq!(fixture.commits(), 1);
}

/// A shell script's executable half: every line that is not a comment, for assertions about
/// what a script does rather than says.
fn commands(script: &str) -> String {
    script
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<&str>>()
        .join("\n")
}

/// The data push's message is private: the one call that pushes a public store's clone hands
/// `roadmap-push.sh` the clone alone, so the public commit takes that script's own subject.
#[test]
fn safe_push_gives_a_public_commit_nothing_of_its_message() {
    let script = commands(&safe_push_script());
    let calls: Vec<&str> = script
        .lines()
        .filter(|line| line.contains("/roadmap-push.sh\""))
        .collect();
    assert_eq!(
        calls,
        vec!["    \"$SCRIPTS/roadmap-push.sh\" \"$clone\" || status=$?"],
        "safe-push.sh pushes a clone in one call, naming the clone alone"
    );
}

/// The data extras are data: nothing in `DATA_EXTRA`, the human-edited data files
/// `safe-push.sh` stages beside the chains, may be source, and `DATA_EXTRA_PATTERN` admits
/// every path in it.
#[test]
fn safe_push_the_data_extras_are_data_and_match_their_pattern() {
    let script = safe_push_script();
    let extras = assignments(&script, "DATA_EXTRA")
        .last()
        .expect("DATA_EXTRA is assigned in safe-push.sh")
        .clone();
    let pattern = assignments(&script, "DATA_EXTRA_PATTERN")
        .last()
        .expect("DATA_EXTRA_PATTERN is assigned in safe-push.sh")
        .clone();
    assert!(!extras.is_empty(), "the widened set names the data files");
    for path in extras.split_whitespace() {
        for forbidden in [
            "app/",
            "web/",
            "scripts/",
            "nix/",
            "docs/",
            "flake.nix",
            "flake.lock",
            "CLAUDE.md",
        ] {
            assert_ne!(path, forbidden, "{forbidden} is source, never a data extra");
        }
        let probe = match path.strip_suffix('/') {
            Some(dir) => format!("{dir}/anything.typ"),
            None => path.to_owned(),
        };
        assert!(
            matches_allowed_pattern(&pattern, &probe),
            "{probe:?} does not match DATA_EXTRA_PATTERN {pattern:?}"
        );
    }
}

/// A wasm module that does not build fails the web inputs, so the gate's `web-inputs` step is red
/// and nothing after it reads an empty module path: here `nix` always fails and the static checks
/// and the wire pass.
#[test]
fn a_failed_module_build_fails_the_web_inputs() {
    let scratch = Scratch::new("web-inputs-nix-fails");
    let scripts = scratch.join("scripts");
    let bin = scratch.join("bin");
    std::fs::create_dir_all(&scripts).expect("scripts dir");
    std::fs::create_dir_all(&bin).expect("bin dir");
    for name in ["web-inputs.sh", "nix-out.sh"] {
        std::fs::copy(repo().join("scripts").join(name), scripts.join(name)).expect("copies");
    }
    for name in ["web-static.sh", "wire.sh"] {
        std::fs::write(scripts.join(name), "exit 0\n").expect("a passing stub");
    }
    let _ = suzatary_testkit::fake_program(
        &bin,
        "nix",
        "#!/bin/sh\necho 'a build failed' >&2\nexit 1\n",
    );
    let init = Command::new("git")
        .args(["init", "-q"])
        .current_dir(&*scratch)
        .status()
        .expect("git init");
    assert!(init.success());

    let out = Command::new("bash")
        .args([
            "-c",
            r#"root="$1"; . "$root/scripts/web-inputs.sh"; code=$?
               echo "code=$code module=[${SUZATARY_PRODROME_WASM:-}] ready=[${SUZATARY_WEB_INPUTS:-}]""#,
            "inputs",
        ])
        .arg(&*scratch)
        .env(
            "PATH",
            format!(
                "{}:{}",
                bin.display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        )
        .env_remove("SUZATARY_PRODROME_WASM")
        .env_remove("SUZATARY_TYPST_WASM")
        .env_remove("SUZATARY_WEB_INPUTS")
        .output()
        .expect("bash runs");
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        said.contains("code=1 module=[] ready=[]"),
        "a failed build fails the inputs and exports nothing: {said} {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The box-local tier is never pushed: the data repository tracks none of it, so the
/// person's prose, the term lists and the mail's private ledger travel only in the vault, and
/// the instance file it does push cannot hold the prose, because `[persona]` refuses its keys.
#[test]
fn the_data_repository_tracks_nothing_of_the_box_local_tier() {
    let Some(instance) = this_box::instance() else {
        eprintln!("skipping: no instance file");
        return;
    };
    let data = instance.data();
    let tracked = Command::new("git")
        .arg("-C")
        .arg(data)
        .args(["ls-files", "--"])
        .arg(instance.local.path())
        .output()
        .expect("git runs");
    if !tracked.status.success() {
        eprintln!("skipping: the data root is not a checkout");
        return;
    }
    assert!(
        tracked.stdout.is_empty(),
        "the data repository tracks box-local files:\n{}",
        String::from_utf8_lossy(&tracked.stdout)
    );
}

/// Other sessions of the account can message a session; the fenced ones take none, whatever the
/// box user's own settings say.
#[test]
fn the_fence_refuses_settings_that_take_messages_from_other_sessions() {
    for (case, line) in [
        ("accept", "\"crossSessionInbound\": \"accept\","),
        ("hold", "\"crossSessionInbound\": \"hold\","),
        ("absent", ""),
    ] {
        let scratch = Scratch::new(&format!("inbound-{case}"));
        let root: &Path = &scratch;
        std::fs::create_dir_all(root.join(".claude")).expect("dir");
        std::fs::create_dir_all(root.join("scripts")).expect("dir");
        let template = std::fs::read_to_string(repo().join(".claude").join("triage-settings.json"))
            .expect("reads")
            .replace("\"crossSessionInbound\": \"refuse\",", line);
        std::fs::write(root.join(".claude").join("triage-settings.json"), template)
            .expect("writes");
        for guard in ["edit-guard.sh", "tool-guard.sh"] {
            suzatary_testkit::copy_program(
                &repo().join("scripts").join(guard),
                &root.join("scripts").join(guard),
            );
        }
        let out = Command::new(repo().join("scripts").join("triage-fence.sh"))
            .arg(root)
            .output()
            .expect("runs");
        assert_eq!(out.status.code(), Some(1), "{case}");
        assert!(out.stdout.is_empty(), "{case}: nothing to run with");
    }
}

/// Every settings file the repository ships for a fenced session refuses other sessions, and
/// the only file that may take them is the interactive session's.
#[test]
fn every_shipped_settings_file_but_the_interactive_one_refuses_other_sessions() {
    let dir = repo().join(".claude");
    let mut seen = 0;
    for entry in std::fs::read_dir(&dir).expect("lists .claude") {
        let path = entry.expect("entry").path();
        let name = path
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        if !name.ends_with("settings.json") || name == "settings.json" {
            continue;
        }
        let cfg: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("reads")).expect("JSON");
        assert_eq!(cfg["crossSessionInbound"], "refuse", "{name}");
        seen += 1;
    }
    assert_eq!(seen, 2, "the triage and the secretary files");
}

fn build_web_script() -> String {
    std::fs::read_to_string(repo().join("scripts").join("build-web.sh"))
        .expect("scripts/build-web.sh reads")
}

/// Every `scripts/<name>.sh` that `scripts/build-web.sh` runs, itself or through a script it
/// sources, is a) carried by the `suzatary-web` derivation's `fileset` in `flake.nix`, or the
/// build cannot find it, and b) invoked through `bash` or sourced with `.`, since the sandbox has
/// no `/usr/bin/env` for a shebang.
#[test]
fn wiring_the_web_derivation_carries_every_script_build_web_runs() {
    let mut names: Vec<String> = Vec::new();
    let mut scripts = vec![("build-web".to_owned(), build_web_script())];
    while let Some((caller, script)) = scripts.pop() {
        for line in commands(&script).lines() {
            let mut rest = line;
            while let Some(idx) = rest.find("scripts/") {
                let after = &rest[idx + "scripts/".len()..];
                let end = after
                    .find(|c: char| {
                        !(c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
                    })
                    .unwrap_or(after.len());
                let token = &after[..end];
                if let Some(name) = token.strip_suffix(".sh")
                    && !name.is_empty()
                {
                    let called = line.trim_start();
                    assert!(
                        called.starts_with("bash ") || called.starts_with(". "),
                        "scripts/{caller}.sh invokes scripts/{name}.sh on a line not \
                         prefixed with `bash ` or `. ` ({line:?}) — a bare exec would break \
                         under the sandbox, which has no /usr/bin/env for a shebang (the \
                         2026-09-22 outage this test pins)"
                    );
                    if called.starts_with(". ") {
                        let sourced = std::fs::read_to_string(
                            repo().join("scripts").join(format!("{name}.sh")),
                        )
                        .expect("a sourced script reads");
                        scripts.push((name.to_owned(), sourced));
                    }
                    names.push(name.to_owned());
                }
                rest = &after[end..];
            }
        }
    }
    assert!(
        !names.is_empty(),
        "scripts/build-web.sh does not name any scripts/<name>.sh script — this test has \
         nothing to check, which means it can no longer catch the 2026-09-22 outage"
    );

    let flake = std::fs::read_to_string(repo().join("flake.nix")).expect("flake.nix reads");
    let derivation_start = flake
        .find("suzatary-web = pkgs.stdenv.mkDerivation")
        .expect("flake.nix names the suzatary-web derivation");
    let after_derivation = &flake[derivation_start..];
    let fileset_start = after_derivation
        .find("fileset = lib.fileset.unions [")
        .expect("suzatary-web declares a fileset = lib.fileset.unions [ ... ] block");
    let block_rest = &after_derivation[fileset_start..];
    let block_end = block_rest
        .find(']')
        .expect("the fileset block closes with ]");
    let block = &block_rest[..block_end];
    assert!(
        block.contains("./web"),
        "the fileset block found at byte {fileset_start} of the suzatary-web derivation \
         does not look like the right one (missing ./web)"
    );

    for name in &names {
        let needle = format!("./scripts/{name}.sh");
        assert!(
            block.contains(&needle),
            "suzatary-web's fileset is missing {needle:?} — scripts/build-web.sh runs it \
             but the derivation does not carry it, which is exactly the 2026-09-22 outage \
             (ef60db05 added the call, the derivation's fileset only listed build-web.sh, \
             so `nix build .#suzatary-web` failed \"No such file or directory\" until \
             db07c247)"
        );
    }
}

/// A wasm module that does not build fails the web inputs, so the gate's `web-inputs` step is red
/// and nothing after it reads an empty module path: here `nix` always fails and the static checks

/// No source reads the machine's zone: an instant is UTC by definition and a day is the owner's
/// (`suzatary_base::zone`), so chrono's local zone would be a third meaning, right only on a box
/// that happens to run in UTC.
#[test]
fn no_source_reads_the_machines_zone() {
    let needles = [
        concat!("chrono::", "Local"),
        concat!("Local", "::now"),
        concat!("naive_", "local"),
    ];
    let app = repo().join("app");
    let mut walk = vec![app.clone()];
    let mut reading = Vec::new();
    while let Some(dir) = walk.pop() {
        for entry in std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("reading {}: {e}", dir.display()))
            .filter_map(Result::ok)
        {
            let path = entry.path();
            if path.file_name().is_some_and(|name| name == "target") {
                continue;
            }
            if path.is_dir() {
                walk.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs")
                && std::fs::read_to_string(&path)
                    .is_ok_and(|text| needles.iter().any(|needle| text.contains(needle)))
            {
                reading.push(
                    path.strip_prefix(&app)
                        .unwrap_or(&path)
                        .display()
                        .to_string(),
                );
            }
        }
    }
    assert!(
        reading.is_empty(),
        "these read the machine's zone: {reading:?}"
    );
}

/// No source cuts the day off an instant it reads as now or as an event's `at`: that is UTC's
/// day, the next one every evening in New York, so a day of an instant is the owner's
/// (`Zone::day`), and the calendar plugin, skipped, takes UTC's day with a day of slack either
/// side, so the owner's day is always inside it.
#[test]
fn no_source_cuts_utcs_day_off_an_instant() {
    let needles = [
        concat!("at())", ".date()"),
        concat!("now())", ".date()"),
        concat!("now.", "date()"),
        concat!(".date_", "naive()"),
    ];
    let app = repo().join("app");
    let mut walk = vec![app.clone()];
    let mut cutting = Vec::new();
    while let Some(dir) = walk.pop() {
        for entry in std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("reading {}: {e}", dir.display()))
            .filter_map(Result::ok)
        {
            let path = entry.path();
            if path
                .file_name()
                .is_some_and(|name| name == "target" || name == "tests" || name == "plugin-ics")
            {
                continue;
            }
            if path.is_dir() {
                walk.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                for (n, line) in text.lines().enumerate() {
                    if needles.iter().any(|needle| line.contains(needle)) {
                        cutting.push(format!(
                            "{}:{}",
                            path.strip_prefix(&app).unwrap_or(&path).display(),
                            n + 1
                        ));
                    }
                }
            }
        }
    }
    assert!(
        cutting.is_empty(),
        "these cut UTC's day off an instant; use the owner's zone (Zone::day): {cutting:?}"
    );
}
