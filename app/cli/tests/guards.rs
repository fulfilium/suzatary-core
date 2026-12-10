//! The repository's shell mechanisms: the containment fence (`scripts/tool-guard.sh`), its
//! backstop (`scripts/edit-guard.sh`), the commit-message hook and its replay, and the scripts and units around them.
//!
//! The guards run as the real script on real hook JSON, since a reimplementation would share the
//! script's bugs.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use suzatary_tooling::data_push::pushed::{Extras, PUSHED, Pushed};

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
#[path = "guards/gate_lanes.rs"]
mod gate_lanes;
#[path = "guards/gate_scripts.rs"]
mod gate_scripts;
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
#[path = "guards/rendering.rs"]
mod rendering;
#[path = "guards/routine.rs"]
mod routine;
#[path = "guards/template.rs"]
mod template;
#[path = "this_box.rs"]
mod this_box;
#[path = "guards/wasm_closure.rs"]
mod wasm_closure;
// What the guards share with the script guards' own target (app/script-guards).
#[path = "../../script-guards/tests/support/gate_list.rs"]
mod gate_list;
#[path = "../../script-guards/tests/support/scratch.rs"]
mod scratch;
use scratch::{Scratch, repo};
#[path = "guards/train.rs"]
mod train;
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
/// containment. It may carry hooks that gate nothing, such as `SessionStart`.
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
    for gate in ["PreToolUse", "PermissionRequest"] {
        assert!(
            cfg["hooks"].get(gate).is_none(),
            "a {gate} hook here gates every interactive session"
        );
    }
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

/// Every store the data push admits is classified by what its pushed objects say: `WORDLESS` (no
/// object holds a person's or a model's words, each with the law test that says so), `BY_DESIGN`
/// (words the owner means to keep in history: the chains, his decisions, his notes, the
/// deployment and its own plugin bundles) or `PENDING` (words still pushed in the clear, owed the same locking by decision
/// `wordsowed`); a store admitted and in no table, or in a table and not admitted, fails, and no
/// store of keys or texts, which hold the words themselves, is ever admitted.
#[test]
fn every_store_the_data_push_admits_is_classified() {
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
    let admitted: std::collections::BTreeSet<String> = PUSHED
        .iter()
        .map(Pushed::staged)
        .chain(Extras::Beside.paths())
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
            !Extras::Beside.admits_path(probe),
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

/// Every file the agent's push would stage is one it admits: an untracked file beside a store's
/// objects (its lock) would refuse the next push; `--untracked-files=all` lists what `git add -A`
/// would stage.
#[test]
fn the_data_push_stages_only_files_it_accepts() {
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
        .args(PUSHED.iter().map(Pushed::staged))
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git status fails in the data tree");
    let refused: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| line.get(3..))
        .filter(|path| !Extras::None.admits_path(path))
        .map(str::to_owned)
        .collect();
    assert!(
        refused.is_empty(),
        "the agent's push would stage files it refuses; track or ignore them in the data \
         repository: {refused:?}"
    );
}

/// The data extras are data: nothing the push stages beside the stores may be source.
#[test]
fn the_data_extras_are_data_and_never_source() {
    let extras = Extras::Beside.paths();
    assert!(!extras.is_empty(), "the widened set names the data files");
    for path in &extras {
        for source in [
            "app/",
            "web/",
            "scripts/",
            "nix/",
            "docs/",
            "flake.nix",
            "flake.lock",
            "CLAUDE.md",
        ] {
            assert_ne!(path, source, "{source} is source, never a data extra");
        }
        let probe = match path.strip_suffix('/') {
            Some(dir) => format!("{dir}/anything.typ"),
            None => path.clone(),
        };
        assert!(Extras::Beside.holds(&probe), "{probe:?} is not held");
        assert!(
            !Extras::None.admits_path(&probe),
            "{probe:?} is not an extra"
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
