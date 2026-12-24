//! What `scripts/roadmap-push.sh` publishes, run as the real script over stub programs: the binary
//! draws a picture that is a function of the objects and records nothing, and door 2 passes every
//! range, so what the tests read is which paths and which commits reach origin.

use super::world::{git, isolated, text, write};
use super::{Scratch, repo};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// `suzatary prodrome draw|record`: the draw writes the two pictures the push stages. Each holds
/// the number of objects, then every object far enough from the next that git merges two pictures
/// as text without a conflict, into a number neither draw gives.
const BINARY: &str = r#"#!/usr/bin/env bash
if [ "$2" = draw ]; then
  store="$4"
  {
    ls "$store/objects" | wc -l
    seq -f 'line %g' 8
    for object in "$store"/objects/*; do printf '\n\n\n\n%s\n\n\n\n\n' "${object##*/}"; done
  } >"$store/roadmap.svg"
  cp "$store/roadmap.svg" "$store/roadmap-dark.svg"
fi
# A test stops a pass at its record with the file `unrecorded` beside the clone.
if [ "$2" = record ] && [ -e "$4/../unrecorded" ]; then exit 1; fi
# Unread, `todo keep`'s input can break the writer's pipe.
if [ "$2" = keep ]; then cat >/dev/null; fi
"#;

/// A public store's clone and its origin, with the push script beside a door 2 that passes.
struct Published {
    scratch: Scratch,
    bin: PathBuf,
}

impl Published {
    /// One object, `objects/mm`, drawn, committed and pushed from `clone`.
    fn begin(name: &str) -> Self {
        let scratch = Scratch::new(name);
        let scripts = scratch.join("scripts");
        std::fs::create_dir_all(&scripts).expect("scripts");
        for script in ["roadmap-push.sh", "public-identity.sh"] {
            std::fs::copy(repo().join("scripts").join(script), scripts.join(script))
                .expect("a script is copied");
        }
        let _ = suzatary_testkit::fake_program(
            &scripts,
            "public-scan.sh",
            "#!/usr/bin/env bash\nexit 0\n",
        );
        let bin = suzatary_testkit::fake_program(&scratch.join("bin"), "suzatary", BINARY);
        git(
            &scratch,
            &["init", "-q", "--bare", "-b", "master", "origin.git"],
        );
        let published = Self { scratch, bin };
        let clone = published.clone_named("clone");
        published.write_elsewhere(&clone, "mm");
        git(&clone, &["fetch", "-q", "origin"]);
        published
    }

    fn origin(&self) -> PathBuf {
        self.scratch.join("origin.git")
    }

    fn clone_named(&self, name: &str) -> PathBuf {
        git(&self.scratch, &["clone", "-q", "origin.git", name]);
        self.scratch.join(name)
    }

    /// An object written, drawn, committed and pushed to origin by its path, as another writer
    /// does: the clone's own `origin/master` stays where it was.
    fn write_elsewhere(&self, clone: &Path, object: &str) {
        write(clone, &format!("objects/{object}/store"), object);
        let drawn = Command::new(&self.bin)
            .args(["prodrome", "draw", "--store"])
            .arg(clone)
            .status()
            .expect("the stub runs");
        assert!(drawn.success());
        git(clone, &["add", "-A"]);
        git(clone, &["commit", "-q", "-m", object]);
        git(clone, &["push", "-q", "../origin.git", "HEAD:master"]);
    }

    fn pass(&self, clone: &Path) -> Output {
        isolated(Command::new(self.scratch.join("scripts/roadmap-push.sh")))
            .arg(clone)
            .args(["master", "."])
            .env("SUZATARY_BIN", &self.bin)
            .output()
            .expect("roadmap-push.sh runs")
    }

    fn push(&self, clone: &Path) -> Output {
        let out = self.pass(clone);
        assert!(out.status.success(), "{}", text(&out.stderr));
        out
    }
}

/// Door 2 reads every commit of the range, so each one holds the pictures its own objects draw,
/// the join of two writers' commits too, though git can merge the pictures as text by itself.
#[test]
fn every_commit_of_a_join_holds_the_pictures_its_objects_draw() {
    let published = Published::begin("roadmap-push-join");
    let clone = published.scratch.join("clone");
    published.write_elsewhere(&published.clone_named("elsewhere"), "aa");
    write(&clone, "objects/zz/store", "zz");
    published.push(&clone);

    let origin = published.origin();
    let commits = git(&origin, &["rev-list", "master"]);
    assert_eq!(commits.lines().count(), 4, "begin, one each, and the join");
    for commit in commits.lines() {
        let objects = git(&origin, &["ls-tree", "--name-only", commit, "objects/"]);
        let picture = git(&origin, &["show", &format!("{commit}:roadmap.svg")]);
        assert_eq!(
            picture.lines().next().map(str::trim),
            Some(objects.lines().count().to_string().as_str()),
            "{commit} holds {objects}"
        );
    }
}

/// A pass stopped between the merge and its record leaves the record owed, and the next pass ends
/// that same join in one commit. Origin moved with objects alone, so the merge has no conflict.
#[test]
fn a_join_stopped_at_its_record_is_ended_by_the_next_pass() {
    let published = Published::begin("roadmap-push-stopped");
    let clone = published.scratch.join("clone");
    let elsewhere = published.clone_named("elsewhere");
    write(&elsewhere, "objects/aa/store", "aa");
    git(&elsewhere, &["add", "-A"]);
    git(&elsewhere, &["commit", "-q", "-m", "objects alone"]);
    git(&elsewhere, &["push", "-q", "../origin.git", "HEAD:master"]);
    write(&clone, "objects/zz/store", "zz");

    let owed = clone.join(".git/suzatary-record-owed");
    write(&published.scratch, "unrecorded", "");
    assert!(!published.pass(&clone).status.success());
    assert!(owed.exists());

    std::fs::remove_file(published.scratch.join("unrecorded")).expect("the record works again");
    published.push(&clone);
    assert!(!owed.exists());
    let origin = published.origin();
    let count = git(&origin, &["rev-list", "--count", "master"]);
    assert_eq!(count.trim(), "4", "begin, one each, and the join");
    let picture = git(&origin, &["show", "master:roadmap.svg"]);
    assert_eq!(picture.lines().next().map(str::trim), Some("3"));
}

/// A clone whose commits reached origin already, under a later one, follows origin with no commit
/// of its own.
#[test]
fn a_clone_only_behind_follows_origin_without_a_commit() {
    let published = Published::begin("roadmap-push-behind");
    let clone = published.scratch.join("clone");
    published.write_elsewhere(&clone, "aa");
    published.write_elsewhere(&published.clone_named("elsewhere"), "zz");
    let before = git(&published.origin(), &["rev-parse", "master"]);

    let out = published.push(&clone);
    assert!(text(&out.stderr).contains("nothing to push"));
    assert_eq!(git(&clone, &["rev-parse", "HEAD"]), before);
    assert_eq!(git(&published.origin(), &["rev-parse", "master"]), before);
}

/// A store with a `claims/` store beside it: only the claims store's objects are published, never
/// its lock, its heads cache or anything else the box keeps there; and with no `claims/` the
/// push is the store's own.
#[test]
fn a_claims_store_carries_its_objects_alone() {
    let published = Published::begin("roadmap-push-claims");
    let clone = published.scratch.join("clone");
    let held = || {
        git(
            &published.origin(),
            &["ls-tree", "-r", "--name-only", "master"],
        )
    };

    write(&clone, "objects/bb/store", "another");
    published.push(&clone);
    assert!(!held().contains("claims"), "{}", held());

    for file in [
        "claims/objects/cc/claim",
        "claims/.heads",
        "claims/.lock",
        "claims/notes.md",
        "claims/roadmap.svg",
    ] {
        write(&clone, file, "text");
    }
    published.push(&clone);
    assert_eq!(
        held()
            .lines()
            .filter(|path| path.starts_with("claims/"))
            .collect::<Vec<_>>(),
        ["claims/objects/cc/claim"],
        "the claims store's objects, and nothing else of it, are published"
    );
}
