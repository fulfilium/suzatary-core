//! The release is the one command that pushes a commit and a tag to the public repository. These
//! tests run `train release` in a clone of a throwaway origin named as a GitHub one, with stubs
//! for `gh`, `nix` and the scripts it calls (`SUZATARY_SCRIPTS`): what a refused scan, a todo
//! found nowhere, a refused plugin bundle and a second run leave on origin, on the tags and on the
//! roadmap.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

const GH: &str = r#"#!/bin/sh
case "$2" in
  repos/example/core/commits/*/pulls)
    sha="$(basename "$(dirname "$2")")"
    if [ -f "$HERE/pulls/$sha" ]; then
      printf '[{"number":%s,"merge_commit_sha":"%s"}]\n' "$(cat "$HERE/pulls/$sha")" "$sha"
    else
      echo '[]'
    fi ;;
  repos/example/core/pulls/*) cat "$HERE/pulls/${2##*/}.json" ;;
  *) exit 64 ;;
esac
"#;

/// `release store`, `known`, `complete` and `cut` and `plugin admit`, as far as the release reads
/// them: a todo is known when `known` lists it, and a bundle is refused where `refused-bundle`
/// exists.
const APP: &str = r#"#!/bin/sh
case "$2" in
  admit) [ ! -e "$HERE/refused-bundle" ] || exit 1 ;;
  store) echo "$HERE/roadmap" ;;
  known)
    shift 4
    for id in "$@"; do
      grep -qx "$id" "$HERE/known" || { echo "$id is nowhere" >&2; exit 3; }
      echo "roadmap $id"
    done ;;
  complete) echo "$*" >>"$HERE/completed.log" ;;
  cut)
    printf 'version = "1.2.0"\n' >"$4/app/release.toml"
    printf '## [1.2.0]\n' >>"$4/CHANGELOG.md"
    echo '{"version":"1.2.0","completes":[]}' ;;
esac
"#;

/// A scan that refuses where `refuse` exists.
const SCAN: &str =
    "#!/bin/sh\n[ ! -e \"$HERE/refuse\" ] || { echo 'CHANGELOG.md:3' >&2; exit 1; }\n";

/// The roadmap's push: one commit of the clone's changes, with the trailers it is given.
const PUSH: &str = r#"#!/bin/sh
clone="$1" subject="$4"
shift 4
cd "$clone" || exit 2
git add -A
git -c user.name=Box -c user.email=box@example.test commit -q --allow-empty -m "$subject" -m "$(printf '%s\n' "$@")" || exit 2
git push -q origin HEAD:master
"#;

/// The head's builds, held by the cache: its app is the stub.
const BUILDS: &str = "#!/bin/sh\nln -sfn \"$HERE/app\" \"$3bin\"\n";

/// The pin moved to origin's master, as `nix flake lock` moves it.
const NIX: &str = r#"#!/bin/sh
printf '{"rev": "%s"}\n' "$(git -C "$HERE/work" rev-parse origin/master)" >flake.lock
"#;

static MADE: AtomicU32 = AtomicU32::new(0);

/// An origin, an author's clone that merges pull requests, the maintainer's clone `work`, and the
/// roadmap with its own origin, under one directory removed when the test ends.
struct Released(PathBuf);

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=Ada", "-c", "user.email=ada@example.test"])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {}", text(&out.stderr));
    text(&out.stdout)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_owned()
}

/// An executable file written by a child process, so a thread's `fork` cannot hold it open.
fn program(path: &Path, body: &str, here: &Path) {
    let (shebang, rest) = body.split_once('\n').expect("a shebang line");
    let body = format!("{shebang}\nHERE='{}'\n{rest}", here.display());
    let mut child = Command::new("/bin/sh")
        .args(["-c", "cat >\"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .expect("sh starts");
    std::io::Write::write_all(&mut child.stdin.take().expect("a stdin"), body.as_bytes())
        .expect("the body is written");
    assert!(child.wait().expect("sh ends").success());
}

impl Released {
    fn new() -> Released {
        let dir = std::env::temp_dir().join(format!(
            "release-{}-{}",
            std::process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&dir).expect("a scratch directory");
        let r = Released(dir);
        for sub in ["bin", "scripts", "app/bin", "pulls", "home"] {
            std::fs::create_dir_all(r.0.join(sub)).expect("a directory");
        }
        let here = r.0.clone();
        program(&here.join("bin/gh"), GH, &here);
        program(&here.join("bin/nix"), NIX, &here);
        program(&here.join("app/bin/suzatary"), APP, &here);
        program(&here.join("scripts/public-scan.sh"), SCAN, &here);
        program(&here.join("scripts/roadmap-push.sh"), PUSH, &here);
        program(
            &here.join("scripts/app-bin.sh"),
            "#!/bin/sh\necho \"$HERE/app\"\n",
            &here,
        );
        program(&here.join("scripts/app-builds.sh"), BUILDS, &here);
        program(
            &here.join("scripts/public-tree.sh"),
            "#!/bin/sh\necho \"$HERE\"\n",
            &here,
        );
        program(
            &here.join("scripts/plugin-bundles.sh"),
            "#!/bin/sh\n",
            &here,
        );
        std::fs::write(here.join("known"), "alpha\nbeta\n").expect("the known todos");
        r.origins();
        r
    }

    fn at(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// The bare origins, the author's clone with release 1.1.0 on master, the maintainer's clone
    /// of it, and the roadmap with one commit.
    fn origins(&self) {
        for bare in ["origin.git", "roadmap.git"] {
            git(&self.0, &["init", "-q", "--bare", "-b", "master", bare]);
        }
        let origin = self.at("origin.git").display().to_string();
        for clone in ["author", "work"] {
            git(&self.0, &["init", "-q", "-b", "master", clone]);
            let dir = self.at(clone);
            git(
                &dir,
                &["remote", "add", "origin", "https://github.com/example/core"],
            );
            git(
                &dir,
                &[
                    "config",
                    &format!("url.{origin}.insteadOf"),
                    "https://github.com/example/core",
                ],
            );
        }
        let author = self.at("author");
        std::fs::write(author.join("CHANGELOG.md"), "# Changelog\n").expect("a changelog");
        std::fs::create_dir(author.join("app")).expect("app");
        std::fs::write(author.join("app/release.toml"), "version = \"1.1.0\"\n")
            .expect("a release");
        git(&author, &["add", "-A"]);
        git(
            &author,
            &[
                "commit",
                "-q",
                "-m",
                "the release 1.1.0",
                "-m",
                "Release: 1.1.0",
            ],
        );
        git(&author, &["push", "-q", "origin", "master"]);
        git(&self.at("work"), &["pull", "-q", "origin", "master"]);

        git(&self.0, &["init", "-q", "-b", "master", "roadmap"]);
        let roadmap = self.at("roadmap");
        let bare = self.at("roadmap.git").display().to_string();
        git(&roadmap, &["remote", "add", "origin", &bare]);
        std::fs::write(roadmap.join("flake.lock"), "{}\n").expect("a lock");
        git(&roadmap, &["add", "-A"]);
        let first = git(&author, &["rev-parse", "master"]);
        let recorded = format!("Shipped: {first}");
        git(
            &roadmap,
            &["commit", "-q", "-m", "the roadmap", "-m", &recorded],
        );
        git(&roadmap, &["push", "-q", "-u", "origin", "master"]);
    }

    /// Pull request `n`, merged into master as GitHub's button merges it, describing itself as `body`.
    fn merges(&self, n: u32, body: &str) -> String {
        let author = self.at("author");
        git(
            &author,
            &["checkout", "-q", "-B", &format!("pr{n}"), "master"],
        );
        std::fs::write(author.join(format!("note{n}.md")), "a note\n").expect("a note");
        git(&author, &["add", "-A"]);
        git(
            &author,
            &["commit", "-q", "-m", &format!("the change of #{n}")],
        );
        git(&author, &["checkout", "-q", "master"]);
        git(
            &author,
            &[
                "merge",
                "-q",
                "--no-ff",
                "-m",
                &format!("Merge pull request #{n}"),
                &format!("pr{n}"),
            ],
        );
        git(&author, &["push", "-q", "origin", "master"]);
        let merge = git(&author, &["rev-parse", "HEAD"]);
        std::fs::write(self.at("pulls").join(&merge), format!("{n}\n")).expect("the answer");
        let json = format!("{{\"body\":\"{}\"}}", body.replace('\n', "\\n"));
        std::fs::write(self.at(&format!("pulls/{n}.json")), json).expect("a description");
        merge
    }

    fn origin(&self, args: &[&str]) -> String {
        git(&self.at("origin.git"), args)
    }

    fn roadmap_origin(&self, args: &[&str]) -> String {
        git(&self.at("roadmap.git"), args)
    }

    fn release(&self) -> Output {
        let path = format!(
            "{}:{}",
            self.at("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        Command::new(env!("CARGO_BIN_EXE_train"))
            .arg("release")
            .current_dir(self.at("work"))
            .env("PATH", path)
            .env("SUZATARY_SCRIPTS", self.at("scripts"))
            .env("HOME", self.at("home"))
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .expect("train runs")
    }

    /// Nothing the release writes has moved: origin's master and tags, the roadmap's master, and
    /// the clone's working tree.
    fn is_unmoved(&self, master: &str, roadmap: &str) {
        assert_eq!(self.origin(&["rev-parse", "master"]), master);
        assert_eq!(self.origin(&["tag"]), "");
        assert_eq!(self.roadmap_origin(&["rev-parse", "master"]), roadmap);
        assert_eq!(git(&self.at("work"), &["status", "--porcelain"]), "");
    }
}

impl Drop for Released {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A release whose commit the scan refuses stops before the push: origin has neither the commit
/// nor the tag, and the clone keeps no tag.
#[test]
fn a_scan_that_refuses_pushes_nothing() {
    let r = Released::new();
    let master = r.merges(1, "A line.\nCompletes: alpha");
    let roadmap = r.roadmap_origin(&["rev-parse", "master"]);
    std::fs::write(r.at("refuse"), "").expect("a refusal");
    let out = r.release();
    assert!(!out.status.success(), "{}", text(&out.stdout));
    assert!(
        text(&out.stderr).contains("Nothing is released"),
        "{}",
        text(&out.stderr)
    );
    r.is_unmoved(&master, &roadmap);
    assert_eq!(git(&r.at("work"), &["tag"]), "");
}

/// A head whose app refuses a pinned plugin bundle is given no version: origin gets no commit and
/// no tag, and the roadmap records nothing.
#[test]
fn a_refused_plugin_bundle_cuts_nothing() {
    let r = Released::new();
    let master = r.merges(1, "Completes: alpha");
    let roadmap = r.roadmap_origin(&["rev-parse", "master"]);
    std::fs::write(r.at("refused-bundle"), "").expect("a refusal");
    let out = r.release();
    assert!(!out.status.success(), "{}", text(&out.stdout));
    r.is_unmoved(&master, &roadmap);
    assert_eq!(git(&r.at("work"), &["tag"]), "");
}

/// A todo neither the roadmap nor the upkeep chain holds stops the release before it writes.
#[test]
fn a_todo_found_nowhere_writes_nothing() {
    let r = Released::new();
    let master = r.merges(1, "Completes: nosuchtodo");
    let roadmap = r.roadmap_origin(&["rev-parse", "master"]);
    let out = r.release();
    assert!(!out.status.success(), "{}", text(&out.stdout));
    assert!(
        text(&out.stderr).contains("Nothing is released"),
        "{}",
        text(&out.stderr)
    );
    r.is_unmoved(&master, &roadmap);
}

/// The release is recorded on the roadmap once, in a commit with the `Shipped:` trailer a second
/// run reads to skip the record; the second run releases nothing.
#[test]
fn a_release_is_recorded_on_the_roadmap_once() {
    let r = Released::new();
    let tasks = r.roadmap_origin(&["rev-parse", "master"]);
    r.merges(1, "Links.\nCompletes: alpha\nAdvances: beta");
    let out = r.release();
    assert!(out.status.success(), "{}", text(&out.stderr));
    let released = r.origin(&["rev-parse", "master"]);
    assert_eq!(
        r.origin(&["log", "-1", "--format=%B", "master"]),
        format!(
            "release: 1.2.0\n\nRelease: 1.2.0\nCompletes: alpha\nAdvances: beta\nTasks: {tasks}"
        )
    );
    assert_eq!(r.origin(&["rev-parse", "v1.2.0^{commit}"]), released);
    let shipped = |r: &Released| {
        r.roadmap_origin(&[
            "log",
            "--format=%(trailers:key=Shipped,valueonly,separator=%x2C)",
            "master",
        ])
        .lines()
        .filter(|line| *line == released)
        .count()
    };
    assert_eq!(shipped(&r), 1);

    let again = r.release();
    assert!(again.status.success(), "{}", text(&again.stderr));
    assert!(
        text(&again.stdout).contains("nothing to release"),
        "{}",
        text(&again.stdout)
    );
    assert_eq!(r.origin(&["rev-parse", "master"]), released);
    assert_eq!(shipped(&r), 1);
}

/// A commit after the last release that edits `app/release.toml` without a `Release:` trailer is
/// no release: the claims of the pull requests before it are still completed.
#[test]
fn an_edit_of_the_release_file_does_not_move_the_last_release() {
    let r = Released::new();
    r.merges(1, "Links.\nCompletes: alpha");
    let author = r.at("author");
    std::fs::write(
        author.join("app/release.toml"),
        "# a comment\nversion = \"1.1.0\"\n",
    )
    .expect("an edit");
    git(&author, &["commit", "-q", "-am", "edit the release file"]);
    git(&author, &["push", "-q", "origin", "master"]);
    let out = r.release();
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(
        r.origin(&["log", "-1", "--format=%B", "master"])
            .contains("Completes: alpha"),
        "the pull request before the edit is still completed"
    );
    assert!(
        std::fs::read_to_string(r.at("completed.log")).is_ok_and(|log| log.contains("alpha")),
        "and recorded done"
    );
}
