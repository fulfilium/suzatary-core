//! The set of paths `scripts/roadmap-push.sh` carries, run as the real script over stub programs:
//! the binary draws and records nothing, and door 2 passes every range, so what the test reads is
//! which paths reach origin.

use super::world::{git, isolated, text, write};
use super::{Scratch, repo};
use std::process::Command;

/// `suzatary prodrome draw|record`: the draw writes the two pictures the push stages.
const BINARY: &str = r#"#!/usr/bin/env bash
if [ "$2" = draw ]; then
  store="$4"
  echo picture >"$store/roadmap.svg"
  echo picture >"$store/roadmap-dark.svg"
fi
# Unread, `todo keep`'s input can break the writer's pipe.
if [ "$2" = keep ]; then cat >/dev/null; fi
"#;

/// A store with a `claims/` store beside it: only the claims store's objects are published, never
/// its lock, its heads cache or anything else the box keeps there; and with no `claims/` the
/// push is the store's own.
#[test]
fn a_claims_store_carries_its_objects_alone() {
    let scratch = Scratch::new("roadmap-push-claims");
    let scripts = scratch.join("scripts");
    for script in ["roadmap-push.sh", "public-identity.sh"] {
        std::fs::create_dir_all(&scripts).expect("scripts");
        std::fs::copy(repo().join("scripts").join(script), scripts.join(script))
            .expect("a script is copied");
    }
    write(&scripts, "public-scan.sh", "#!/usr/bin/env bash\nexit 0\n");
    let _ = std::process::Command::new("chmod")
        .arg("+x")
        .arg(scripts.join("public-scan.sh"))
        .status();
    let bin = suzatary_testkit::fake_program(&scratch.join("bin"), "suzatary", BINARY);
    let origin = scratch.join("origin.git");
    git(
        &scratch,
        &["init", "-q", "--bare", "-b", "master", "origin.git"],
    );
    git(&scratch, &["clone", "-q", "origin.git", "clone"]);
    let clone = scratch.join("clone");
    write(&clone, "objects/aa/store", "a store object");
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-q", "-m", "begin"]);
    git(&clone, &["push", "-q", "origin", "HEAD:master"]);
    let push = |clone: &std::path::Path| {
        isolated(Command::new(scripts.join("roadmap-push.sh")))
            .arg(clone)
            .args(["master", "."])
            .env("SUZATARY_BIN", &bin)
            .output()
            .expect("roadmap-push.sh runs")
    };
    let held = || git(&origin, &["ls-tree", "-r", "--name-only", "master"]);

    write(&clone, "objects/bb/store", "another");
    let plain = push(&clone);
    assert!(plain.status.success(), "{}", text(&plain.stderr));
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
    let claims = push(&clone);
    assert!(claims.status.success(), "{}", text(&claims.stderr));
    assert_eq!(
        held()
            .lines()
            .filter(|path| path.starts_with("claims/"))
            .collect::<Vec<_>>(),
        ["claims/objects/cc/claim"],
        "the claims store's objects, and nothing else of it, are published"
    );
}
