//! The release (`scripts/release.sh`), run as the real script in a clone whose origin is a
//! throwaway repository named as a GitHub one, a stub `gh` that answers which pull request merged
//! each commit of master and with what description, and the train's fixture deployment, whose
//! roadmap the release reads and records on.

use super::Scratch;
use super::repo;
use super::train::{
    CHANGELOG, a_release_deployment, completions, isolated, pinned, release_env, release_files,
    roadmap_origin, run_git, shipped, text, write,
};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The stub `gh`: `api repos/example/core/commits/<sha>/pulls` prints `pulls/<sha>` (the pull
/// request whose merge commit it is, none where absent), and `api repos/example/core/pulls/<n>`
/// prints `pulls/<n>.body`; any other call fails.
const GH: &str = r#"#!/bin/sh
here="$(cd "$(dirname "$0")/.." && pwd)"
echo "gh $*" >>"$here/gh.log"
case "$1 $2" in
  "api repos/example/core/commits/"*/pulls) cat "$here/pulls/$(basename "$(dirname "$2")")" 2>/dev/null; exit 0 ;;
  "api repos/example/core/pulls/"*) cat "$here/pulls/${2##*/}.body" ;;
  *) exit 64 ;;
esac
"#;

/// An origin named `https://github.com/example/core` (rewritten to a local bare repository), the
/// author's clone that merges pull requests into its master, and the maintainer's clone.
struct Released {
    scratch: Scratch,
    instance: PathBuf,
}

impl Released {
    fn new(name: &str) -> Released {
        let scratch = Scratch::new(&format!("release-{name}"));
        let data = scratch.join("data");
        std::fs::create_dir_all(&data).expect("a data root");
        let instance = a_release_deployment(&data);
        run_git(
            &scratch,
            &["init", "-q", "--bare", "-b", "master", "origin.git"],
        );
        let origin = scratch.join("origin.git").display().to_string();
        for clone in ["author", "work"] {
            run_git(&scratch, &["init", "-q", "-b", "master", clone]);
            let dir = scratch.join(clone);
            run_git(
                &dir,
                &["remote", "add", "origin", "https://github.com/example/core"],
            );
            let rewrite = format!("url.{origin}.insteadOf");
            run_git(
                &dir,
                &["config", &rewrite, "https://github.com/example/core"],
            );
        }
        let author = scratch.join("author");
        write(
            &author,
            "CHANGELOG.md",
            &CHANGELOG.replace("0.1.0", "1.1.0"),
        );
        for (path, content) in release_files("1.1.0") {
            write(&author, path, &content);
        }
        run_git(&author, &["add", "-A"]);
        run_git(&author, &["commit", "-q", "-m", "the release 1.1.0"]);
        run_git(&author, &["push", "-q", "origin", "master"]);
        run_git(&scratch.join("work"), &["pull", "-q", "origin", "master"]);
        let _ = suzatary_testkit::fake_program(&scratch.join("bin"), "gh", GH);
        std::fs::create_dir_all(scratch.join("pulls")).expect("the stub's answers");
        Released { scratch, instance }
    }

    fn data(&self) -> PathBuf {
        self.scratch.join("data")
    }

    /// Pull request `n` writing `files`, merged into master with a merge commit as GitHub's
    /// button makes it, with `body` as its description.
    fn merges(&self, n: u32, files: &[(&str, &str)], body: &str) -> String {
        let author = self.scratch.join("author");
        run_git(
            &author,
            &["checkout", "-q", "-B", &format!("pr{n}"), "master"],
        );
        for (path, content) in files {
            write(&author, path, content);
        }
        run_git(&author, &["add", "-A"]);
        run_git(
            &author,
            &["commit", "-q", "-m", &format!("the change of #{n}")],
        );
        run_git(&author, &["checkout", "-q", "master"]);
        let subject = format!("Merge pull request #{n} from example/pr{n}");
        run_git(
            &author,
            &["merge", "-q", "--no-ff", "-m", &subject, &format!("pr{n}")],
        );
        run_git(&author, &["push", "-q", "origin", "master"]);
        let merge = run_git(&author, &["rev-parse", "HEAD"]);
        let pulls = self.scratch.join("pulls");
        std::fs::write(pulls.join(&merge), format!("{n}\n")).expect("the stub's answer");
        std::fs::write(pulls.join(format!("{n}.body")), body).expect("a description");
        merge
    }

    fn origin(&self, args: &[&str]) -> String {
        run_git(&self.scratch.join("origin.git"), args)
    }

    /// `scripts/release.sh` in the maintainer's clone, with none of this test's own variables
    /// that the steps read.
    fn release(&self) -> Output {
        self.release_as(None)
    }

    /// The same, on a machine whose `~/.gitconfig` names `identity` (a `user.name`, a
    /// `user.email`) and whose environment names no author.
    fn release_as(&self, identity: Option<(&str, &str)>) -> Output {
        let mut cmd = isolated(Command::new(repo().join("scripts/release.sh")));
        for (name, _) in std::env::vars_os() {
            let name = name.to_string_lossy();
            if ["SUZATARY_", "CARGO", "RUST", "TYPST"]
                .iter()
                .any(|family| name.starts_with(family))
            {
                cmd.env_remove(&*name);
            }
        }
        cmd.current_dir(self.scratch.join("work"))
            .envs(release_env(&self.instance))
            .env("SUZATARY_TRAIN_GH", self.scratch.join("bin/gh"));
        if let Some((name, email)) = identity {
            let global = self.scratch.join("gitconfig");
            std::fs::write(
                &global,
                format!("[user]\n\tname = {name}\n\temail = {email}\n"),
            )
            .expect("a global git configuration");
            cmd.env("GIT_CONFIG_GLOBAL", &global);
            for var in [
                "GIT_AUTHOR_NAME",
                "GIT_AUTHOR_EMAIL",
                "GIT_COMMITTER_NAME",
                "GIT_COMMITTER_EMAIL",
            ] {
                cmd.env_remove(var);
            }
        }
        cmd.output().expect("release.sh runs")
    }
}

/// The pull requests merged since the last release are released as one commit and tag on master,
/// and recorded once on the roadmap: a roadmap todo done there with the release, an upkeep todo
/// done on its chain with its pull request, an advanced todo named in the roadmap commit, the pin
/// at the release. Running it again releases and records nothing.
#[test]
fn release_cuts_what_master_merged_and_records_it_on_the_roadmap() {
    let r = Released::new("cut");
    let data = r.data();
    let tasks = roadmap_origin(&data, &["rev-parse", "master"]);
    r.merges(
        1,
        &[("changelog.d/links.md", "### Added\n- calendar links\n")],
        "Links in the calendar.\r\n\r\nCompletes: calendarlinks, opsonly\r\n",
    );
    let second = r.merges(
        2,
        &[("notes.md", "a note\n")],
        "A note.\n\nAdvances: bravo\n",
    );

    let out = r.release();
    assert!(out.status.success(), "{}", text(&out.stderr));
    let released = r.origin(&["rev-parse", "master"]);
    assert!(
        text(&out.stdout).contains(&format!("released: 1.2.0, master is {released}")),
        "{}",
        text(&out.stdout)
    );
    assert_eq!(
        r.origin(&["rev-parse", "master^"]),
        second,
        "on what master merged"
    );
    assert_eq!(r.origin(&["rev-parse", "v1.2.0^{commit}"]), released);
    let message = r.origin(&["log", "-1", "--format=%B", "master"]);
    assert_eq!(
        message,
        format!(
            "release: 1.2.0\n\nRelease: 1.2.0\nCompletes: calendarlinks\nAdvances: bravo\nTasks: {tasks}"
        ),
        "the release names the roadmap's todos alone"
    );
    assert_eq!(
        r.origin(&["diff", "--name-only", "master^", "master"]),
        "CHANGELOG.md\napp/release.toml\nchangelog.d/links.md"
    );
    let changelog = r.origin(&["show", "master:CHANGELOG.md"]);
    assert!(
        changelog.contains("## [1.2.0] - ") && !changelog.contains("opsonly"),
        "{changelog}"
    );

    assert_eq!(
        shipped(&data, &released),
        1,
        "one roadmap commit records it"
    );
    let head = roadmap_origin(&data, &["log", "-1", "--format=%B", "master"]);
    assert!(
        head.starts_with("Ship 1.2.0") && head.contains("Advances: bravo"),
        "{head}"
    );
    assert_eq!(
        roadmap_origin(&data, &["show", "master:flake.lock"]),
        pinned(&released).trim(),
        "the roadmap pins the release"
    );
    assert_eq!(
        completions(&data, "roadmap", "calendarlinks"),
        vec![("assistant".to_owned(), "the release 1.2.0".to_owned())]
    );
    assert_eq!(
        completions(&data, "events-ops", "opsonly"),
        vec![("assistant".to_owned(), "PR #1, 1.2.0".to_owned())]
    );
    assert!(
        completions(&data, "roadmap", "bravo").is_empty(),
        "advanced, not done"
    );

    let again = r.release();
    assert!(again.status.success(), "{}", text(&again.stderr));
    assert!(
        text(&again.stdout).contains("nothing to release"),
        "{}",
        text(&again.stdout)
    );
    assert_eq!(r.origin(&["rev-parse", "master"]), released);
    assert_eq!(shipped(&data, &released), 1);
    assert_eq!(completions(&data, "events-ops", "opsonly").len(), 1);
}

/// A todo neither the roadmap nor the upkeep chain holds, or a word that is no todo id, stops the
/// release before it writes anything, naming the cause.
#[test]
fn release_refuses_a_todo_found_nowhere_and_writes_nothing() {
    for (n, body, said) in [
        (
            1,
            "Completes: nosuchtodo\n",
            "neither the roadmap nor the upkeep chain",
        ),
        (2, "Advances: Not-An-Id\n", "is not a todo id"),
    ] {
        let r = Released::new(&format!("refused-{n}"));
        let merge = r.merges(n, &[("notes.md", "a note\n")], body);
        let roadmap = roadmap_origin(&r.data(), &["rev-parse", "master"]);
        let out = r.release();
        assert!(!out.status.success(), "{}", text(&out.stdout));
        let stderr = text(&out.stderr);
        assert!(
            stderr.contains(said) && stderr.contains("Nothing is released"),
            "{stderr}"
        );
        assert_eq!(r.origin(&["rev-parse", "master"]), merge);
        assert_eq!(r.origin(&["tag"]), "");
        assert_eq!(roadmap_origin(&r.data(), &["rev-parse", "master"]), roadmap);
        assert_status_clean(&r.scratch.join("work"));
    }
}

fn assert_status_clean(clone: &Path) {
    assert_eq!(
        run_git(clone, &["status", "--porcelain"]),
        "",
        "the clone is as it was"
    );
}

const PUBLIC: &str = "Suzatary <publish@suzatary.invalid>";

/// The release commit and the tag carry the one public identity, whatever the machine's git
/// configuration names: a term of the deployment's lists there reaches origin in no object.
#[test]
fn release_publishes_under_the_fixed_identity_whatever_the_machine_holds() {
    let r = Released::new("identity");
    r.merges(1, &[("notes.md", "a note\n")], "A note.\n");
    let out = r.release_as(Some(("zzperson Ada", "ada@example.test")));
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(
        r.origin(&["log", "-1", "--format=%an <%ae>|%cn <%ce>", "master"]),
        format!("{PUBLIC}|{PUBLIC}")
    );
    let tag = r.origin(&["tag"]);
    assert!(!tag.is_empty(), "the release is tagged");
    assert_eq!(
        r.origin(&[
            "for-each-ref",
            "--format=%(taggername) <%(taggeremail:trim)>",
            "refs/tags"
        ]),
        PUBLIC
    );
    let everything = r.origin(&["cat-file", "-p", &tag])
        + &r.origin(&["log", "--all", "--format=%an %ae %cn %ce%n%B"]);
    assert!(!everything.contains("zzperson"), "{everything}");
}

/// A release whose commit holds a listed term stops before the push, naming where, and leaves
/// origin without the commit and the tag.
#[test]
fn release_scans_its_own_commit_and_pushes_nothing_on_a_hit() {
    let r = Released::new("scanned");
    let merge = r.merges(
        1,
        &[("changelog.d/zz.md", "### Added\n- a line naming zzperson\n")],
        "A line.\n",
    );
    let out = r.release();
    assert!(!out.status.success(), "{}", text(&out.stdout));
    let stderr = text(&out.stderr);
    assert!(
        stderr.contains("CHANGELOG.md") && stderr.contains("Nothing is released"),
        "{stderr}"
    );
    assert!(
        !stderr.contains("zzperson"),
        "a hit is named by place alone: {stderr}"
    );
    assert_eq!(r.origin(&["rev-parse", "master"]), merge);
    assert_eq!(r.origin(&["tag"]), "");
    assert_eq!(run_git(&r.scratch.join("work"), &["tag"]), "");
}
