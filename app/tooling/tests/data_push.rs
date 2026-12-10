//! `train data-push` over a throwaway data repository pushed to a bare origin beside it, with a
//! code checkout whose `scripts/app-bin.sh` records each verb it is asked for and answers as
//! told. What decides whether a push may go: a file the allowlist refuses, a verification that
//! fails, and a dry run, which reaches no remote.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

static MADE: AtomicU32 = AtomicU32::new(0);

struct Fixture {
    root: PathBuf,
}

fn git(dir: &Path, args: &[&str]) -> Output {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=Ada", "-c", "user.email=ada@example.test"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {out:?}");
    out
}

fn script(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("dirs");
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).expect("written");
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
}

impl Fixture {
    /// A data tree with one seed commit pushed to its origin; the verifier exits `verify`.
    fn new(verify: u8) -> Fixture {
        let root = std::env::temp_dir().join(format!(
            "data-push-{}-{}",
            std::process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));
        let fixture = Fixture { root };
        std::fs::create_dir_all(fixture.data()).expect("data dir");
        git(
            &fixture.root,
            &["init", "-q", "--bare", "-b", "master", "remote.git"],
        );
        git(&fixture.data(), &["init", "-q", "-b", "master"]);
        std::fs::write(fixture.data().join("instance.toml"), "# a fixture\n").expect("instance");
        git(&fixture.data(), &["add", "-A"]);
        git(&fixture.data(), &["commit", "-q", "-m", "seed"]);
        let remote = fixture.root.join("remote.git");
        git(
            &fixture.data(),
            &["remote", "add", "origin", &remote.to_string_lossy()],
        );
        git(&fixture.data(), &["push", "-q", "-u", "origin", "master"]);
        // `instance public` names no public store: the data push alone is under test.
        script(
            &fixture.root.join("code/scripts/app-bin.sh"),
            &format!(
                "echo \"$@\" >> '{}'\n[ \"$1\" != instance ] || exit 0\nexit {verify}",
                fixture.root.join("asked").display()
            ),
        );
        fixture
    }

    fn data(&self) -> PathBuf {
        self.root.join("data")
    }

    fn write(&self, rel: &str) {
        let path = self.data().join(rel);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("dirs");
        std::fs::write(path, "x\n").expect("written");
    }

    fn object(&self) -> String {
        let rel = format!("inbox/objects/{}.py", "a".repeat(64));
        self.write(&rel);
        rel
    }

    fn train(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_train"))
            .arg("data-push")
            .args(["--repo".as_ref(), self.root.join("code").as_os_str()])
            .args([
                "--instance".as_ref(),
                self.data().join("instance.toml").as_os_str(),
            ])
            .args(args)
            .env("GIT_AUTHOR_NAME", "Ada")
            .env("GIT_AUTHOR_EMAIL", "ada@example.test")
            .env("GIT_COMMITTER_NAME", "Ada")
            .env("GIT_COMMITTER_EMAIL", "ada@example.test")
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "commit.gpgsign")
            .env("GIT_CONFIG_VALUE_0", "false")
            .output()
            .expect("train runs")
    }

    fn asked(&self) -> String {
        std::fs::read_to_string(self.root.join("asked")).unwrap_or_default()
    }
}

fn commits(repo: &Path, rev: &str) -> usize {
    let out = git(repo, &["rev-list", "--count", rev]);
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .expect("a count")
}

fn said(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// What a commit carries is bounded by the allowlist itself: a file under a staged store that the
/// allowlist refuses (a stray beside the objects) is staged into the judged copy of the index
/// and refused there, and the push commits nothing and leaves the index as it was.
#[test]
fn a_staged_file_the_allowlist_refuses_commits_nothing() {
    let fixture = Fixture::new(0);
    fixture.object();
    fixture.write("inbox/stray.txt");
    let out = fixture.train(&["commit", "a push"]);
    assert!(
        !out.status.success(),
        "a refused file was committed: {}",
        said(&out)
    );
    assert!(said(&out).contains("inbox/stray.txt"), "{}", said(&out));
    assert_eq!(commits(&fixture.data(), "HEAD"), 1);
    assert!(
        git(&fixture.data(), &["diff", "--cached", "--name-only"])
            .stdout
            .is_empty()
    );
}

/// A quiet pass verifies nothing, and a failed verification of pending data commits nothing.
#[test]
fn verification_gates_the_commit_and_a_quiet_pass_asks_for_none() {
    let fixture = Fixture::new(1);
    let out = fixture.train(&["commit", "a push"]);
    assert!(out.status.success(), "{}", said(&out));
    assert!(!fixture.asked().lines().any(|verb| verb == "verify"));
    fixture.object();
    let out = fixture.train(&["commit", "a push"]);
    assert!(
        !out.status.success(),
        "a failed verification was committed past: {}",
        said(&out)
    );
    assert!(fixture.asked().lines().any(|verb| verb == "verify"));
    assert_eq!(commits(&fixture.data(), "HEAD"), 1);
}

/// `--dry` is the push up to its commit: it says what it would commit, commits nothing and reaches
/// no remote, and the same tree pushed for real does reach it, so the watch is live.
#[test]
fn a_dry_run_commits_nothing_and_reaches_no_remote() {
    let fixture = Fixture::new(0);
    let touched = fixture.root.join("origin-touched");
    let wrapper = fixture.root.join("watch-receive-pack");
    script(
        &wrapper,
        &format!(
            "touch '{}'\nexec git-receive-pack \"$@\"",
            touched.display()
        ),
    );
    git(
        &fixture.data(),
        &[
            "config",
            "remote.origin.receivepack",
            &format!("'{}'", wrapper.display()),
        ],
    );
    let rel = fixture.object();
    let out = fixture.train(&["dry"]);
    assert!(out.status.success(), "{}", said(&out));
    assert!(
        said(&out).contains(&format!("it would commit:\nA\t{rel}\n")),
        "{}",
        said(&out)
    );
    assert_eq!(commits(&fixture.data(), "HEAD"), 1);
    assert!(!touched.exists(), "a dry run reached the origin");

    let out = fixture.train(&["commit", "a push"]);
    assert!(out.status.success(), "{}", said(&out));
    assert!(touched.exists(), "the watch never saw the real push");
    assert_eq!(commits(&fixture.root.join("remote.git"), "master"), 2);
}
