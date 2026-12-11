//! What suzatary-core's runners build from a publication or a gate commit, pinned from the
//! workflow's source: `publication.yml` is the one writer of the binary cache, run only as
//! master's copy, running nothing of the tree but Nix's evaluation and its sandboxed builds.

use super::{Scratch, repo};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

fn workflow(name: &str) -> String {
    std::fs::read_to_string(repo().join(".github/workflows").join(name))
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The text from `start` up to the next non-blank line indented no deeper than it: one YAML
/// key's block, comments before the next key excluded.
fn section<'a>(text: &'a str, start: &str) -> &'a str {
    let from = text.find(start).unwrap_or_else(|| panic!("no {start:?}"));
    let indent = start.len() - start.trim_start().len();
    let rest = &text[from + start.len()..];
    let to = rest
        .lines()
        .scan(0, |at, line| {
            let here = *at;
            *at += line.len() + 1;
            Some((here, line))
        })
        .skip(1)
        .find(|(_, line)| {
            let trimmed = line.trim_start();
            !trimmed.is_empty() && line.len() - trimmed.len() <= indent
        })
        .map_or(rest.len(), |(at, _)| at);
    &text[from..from + start.len() + to]
}

/// The publication cache runs only on master's ref when the owner started it, never on a pull
/// request or a gate branch, and keeps the token from the tree: `build` names no secret, and
/// `push`, in the environment `cachix`, hands the token to its last step alone.
#[test]
fn publication_cache_holds_its_token_on_master_alone() {
    let text = workflow("publication.yml");
    assert_eq!(
        section(&text, "\non:").trim(),
        "on:\n  push:\n    branches: [master]\n  workflow_dispatch:\n    inputs:\n      commit:\n        \
         description: The commit of suzatary-core to build, a full commit id\n        \
         required: true\n        type: string",
        "a push to master or a dispatch, and nothing else"
    );
    assert!(text.contains("\nrun-name: Publication cache ${{ inputs.commit || github.sha }}\n"));
    let build = section(&text, "\n  build:");
    let push = section(&text, "\n  push:\n    needs: build");
    let gate = "    if: ${{ !github.event.repository.private && github.ref == 'refs/heads/master' \
                && github.triggering_actor == 'bmabsout' }}\n";
    for (name, job) in [("build", build), ("push", push)] {
        assert!(
            job.contains(gate),
            "{name} runs on master, started by the owner: {job}"
        );
        assert!(
            job.contains("    permissions:\n      contents: read\n"),
            "{name}'s token reads only"
        );
    }
    assert!(
        !build.contains("environment:") && !build.contains("secrets."),
        "the build job holds no secret"
    );
    assert!(push.contains("    needs: build\n") && push.contains("    environment: cachix\n"));
    assert_eq!(text.matches("environment:").count(), 1);
    assert_eq!(text.matches("secrets.").count(), 1, "one secret, once");
    let last = push.rfind("      - name:").expect("steps");
    assert!(
        push[last..].contains("CACHIX_AUTH_TOKEN: ${{ secrets.CACHIX_AUTH_TOKEN }}"),
        "the token is the last step's alone"
    );
    // The APK bakes in the deployment's box name and Firebase project, read from the
    // environment under --impure alone: a public cache holds nothing built that way.
    let code: String = text
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect();
    for never in ["--impure", "PORTAL", "apk", "vars."] {
        assert!(!code.contains(never), "builds nothing with {never}");
    }
    assert!(!code.contains("gate/"), "no gate branch runs it");
}

/// The build job takes its input only as a full commit id through the environment and runs
/// nothing of that tree but Nix's evaluation and sandboxed builds (never `nix run`, `nix develop`
/// or `nix shell`), and the push job reads nothing the build made until master's cachix is built.
#[test]
fn publication_cache_runs_only_masters_code_over_the_tree() {
    let text = workflow("publication.yml");
    let build = section(&text, "\n  build:");
    let push = section(&text, "\n  push:\n    needs: build");
    let inputs: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("inputs."))
        .map(str::trim)
        .collect();
    assert_eq!(
        inputs,
        [
            "run-name: Publication cache ${{ inputs.commit || github.sha }}",
            "COMMIT: ${{ inputs.commit || github.sha }}",
        ],
        "the input is the run-name's and an environment variable's alone"
    );
    let commit = section(build, "      - name: The commit");
    assert!(commit.contains(r#"[[ "$COMMIT" =~ ^[0-9a-f]{40}$ ]] ||"#));
    assert_eq!(build.matches("persist-credentials: false").count(), 2);
    assert_eq!(push.matches("persist-credentials: false").count(), 1);
    assert_eq!(push.matches("actions/checkout@").count(), 1, "master alone");
    assert!(!push.contains("ref:") && !push.contains("path: tree"));
    let tree = section(build, "      - name: Checkout the tree to build");
    assert!(
        tree.contains("ref: ${{ steps.commit.outputs.sha }}\n") && tree.contains("path: tree\n")
    );
    let at = |job: &str, needle: &str| {
        job.find(needle)
            .unwrap_or_else(|| panic!("the job has {needle:?}"))
    };
    let check = section(build, "      - name: The tree holds no private history");
    assert!(
        check.contains("run: scripts/public-source.sh tree\n")
            && !check.contains("continue-on-error"),
        "master's tripwire over the tree, a step that fails the job: {check}"
    );
    assert!(at(build, "cache-nix-action/restore@") < at(build, check));
    assert!(at(build, check) < at(build, "      - name: Build what a deploy builds"));
    assert!(!text.contains("cache-nix-action/save@"), "never saved");
    // Every build is of the tree, with no flake configuration of its own and no lock written, and of
    // an output this list names: what a deploy builds, the train's tool a deploy fetches, the
    // harness a plugin's author runs, what the gate's live half reads, and the development modules
    // the gate's tests read.
    let allowed = [
        "suzatary",
        "suzatary-tooling",
        "suzatary-web",
        "suzatary-plugins",
        "plugin-check",
        "suzatary-fixture",
        "suzatary-web-ts",
        "suzatary-vector-json",
        "suzatary-wasm",
        "suzatary-views-wasm",
        "suzatary-typeset-wasm",
        "suzatary-wasm-dev",
        "suzatary-views-wasm-dev",
    ];
    // Master's own tool, built from the flake of the checkout before anything of the tree is read.
    let tool = "nix build --option accept-flake-config false --no-update-lock-file --out-link train-tool .#suzatary-tooling";
    assert_eq!(build.matches(tool).count(), 1, "master's train tool, once");
    assert!(
        at(build, tool) < at(build, "      - name: Checkout the tree to build")
            || at(build, tool) < at(build, "      - name: The tree holds no private history")
    );
    let builds: Vec<&str> = build
        .lines()
        .filter(|l| l.contains("nix build --") && !l.contains(".#suzatary-tooling"))
        .collect();
    assert_eq!(builds.len(), 1, "one build: {builds:?}");
    assert!(
        builds[0].contains(
            "nix build --option accept-flake-config false --no-update-lock-file \
             --print-build-logs --no-link --json \"${outputs[@]/#*=/./tree#}\""
        ),
        "the build of the outputs listed, with no flake configuration of its own and no lock \
         written: {}",
        builds[0]
    );
    assert_eq!(
        published_outputs(&text)
            .into_iter()
            .collect::<BTreeSet<_>>(),
        allowed.iter().map(|a| (*a).to_owned()).collect(),
        "every allowed output is built, and nothing else"
    );
}

/// The push job, which holds the token, runs nothing of the build job's and compiles nothing: master's
/// tools are built by Nix before the build job's paths are read, and the served references come from
/// the caches before the import.
#[test]
fn publication_push_builds_masters_tools_before_reading_the_build() {
    let text = workflow("publication.yml");
    let push = section(&text, "\n  push:\n    needs: build");
    let at = |job: &str, needle: &str| {
        job.find(needle)
            .unwrap_or_else(|| panic!("the job has {needle:?}"))
    };
    let code: Vec<&str> = text
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect();
    for never in ["nix run", "nix develop", "nix shell"] {
        assert!(
            !code.iter().any(|l| l.contains(never)),
            "nothing runs {never}"
        );
    }
    for built in [
        "nix build --inputs-from . --out-link cachix nixpkgs#cachix\n",
        "nix build --option accept-flake-config false --no-update-lock-file --out-link train-tool .#suzatary-tooling\n",
    ] {
        assert!(
            at(push, built) < at(push, "actions/download-artifact@"),
            "master's {built} is built before anything of the build job is read"
        );
    }
    assert!(
        !push
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .any(|l| l.contains("scripts/train.sh") || l.contains("cargo")),
        "the push job runs the tool nix built, and compiles nothing"
    );
    let import = section(push, "      - name: Import the paths");
    assert!(
        import.find("nix-store --realise") < import.find("nix-store --import"),
        "the served references come from the caches first"
    );
}

pub(super) fn published_outputs(text: &str) -> Vec<String> {
    let start = text.find("outputs=(").expect("the build lists its outputs") + "outputs=(".len();
    let end = start + text[start..].find(')').expect("the list ends");
    text[start..end]
        .split_whitespace()
        .filter_map(|o| o.split_once('=').map(|(_, output)| output.to_owned()))
        .collect()
}

/// `scripts/public-source.sh` passes a checkout none of whose files `.gitattributes` marks
/// `export-ignore`, and refuses one holding such a file, naming it, whether the mark is on the
/// file or on a directory above it.
#[test]
fn public_source_refuses_a_checkout_holding_the_private_history() {
    let scratch = Scratch::new("public-source");
    let checkout = |name: &str, files: &[(&str, &str)]| {
        let dir = scratch.join(name);
        for (rel, body) in files {
            let path = dir.join(rel);
            std::fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
            std::fs::write(path, body).expect("a file");
        }
        git(&dir, &["init", "-q"]);
        git(&dir, &["add", "-A"]);
        dir
    };
    let check = |dir: &Path| {
        let out = Command::new(repo().join("scripts/public-source.sh"))
            .arg(dir)
            .output()
            .expect("public-source.sh runs");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    let public = checkout(
        "public",
        &[("flake.nix", "{}\n"), ("CHANGELOG.md", "# Changelog\n")],
    );
    assert_eq!(check(&public).0, Some(0), "{}", check(&public).1);
    for (name, mark) in [
        ("file", "/docs/history.md export-ignore\n"),
        ("directory", "/docs/** export-ignore\n"),
    ] {
        let private = checkout(
            name,
            &[
                ("flake.nix", "{}\n"),
                ("docs/history.md", "private\n"),
                (".gitattributes", mark),
            ],
        );
        let (code, said) = check(&private);
        assert_eq!(code, Some(1), "{name}: {said}");
        assert!(said.contains("docs/history.md"), "{name}: {said}");
        assert!(!said.contains("flake.nix"), "{name}: {said}");
    }
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// No workflow but publication.yml, and no script or Nix file of the box but
/// the train's `core-settings` (`app/tooling/src/core_settings.rs`), which hands it to GitHub,
/// names the Cachix token or pushes to a binary cache, so the box, holding the private tree, has no path to the cache.
#[test]
fn publication_yml_alone_writes_to_the_cachix() {
    let pushes = [
        "cachix push",
        "cachix -- push",
        "cachix-action",
        "authToken",
        "environment: cachix",
    ];
    let mut writers = Vec::new();
    let mut namers = Vec::new();
    for dir in [
        ".github/workflows",
        "scripts",
        "scripts/hooks",
        "nix",
        "app/tooling/src",
    ] {
        for entry in std::fs::read_dir(repo().join(dir)).expect(dir) {
            let path = entry.expect("a file").path();
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let rel = path
                .strip_prefix(repo())
                .expect("in the repository")
                .to_string_lossy()
                .into_owned();
            if pushes.iter().any(|word| text.contains(word)) {
                writers.push(rel.clone());
            }
            if text.contains("CACHIX_AUTH_TOKEN") {
                namers.push(rel);
            }
        }
    }
    let flake = std::fs::read_to_string(repo().join("flake.nix")).expect("flake.nix");
    assert!(
        !pushes.iter().any(|word| flake.contains(word)) && !flake.contains("CACHIX_AUTH_TOKEN")
    );
    namers.sort();
    assert_eq!(writers, [".github/workflows/publication.yml"]);
    assert_eq!(
        namers,
        [
            ".github/workflows/publication.yml",
            "app/tooling/src/core_settings.rs"
        ]
    );
}
