//! `flake.nix`'s `wasmSrc` holds the library crates the browser modules depend on and no others:
//! a missing crate fails a module's build, an extra one rebuilds the wasm layers for nothing.

use super::repo;
use std::collections::BTreeSet;
use std::process::Command;

/// The quoted words of the Nix list `<name> = [ … ];`.
fn nix_list(flake: &str, name: &str) -> BTreeSet<String> {
    let at = flake
        .find(&format!("{name} = ["))
        .expect("the list is in flake.nix");
    let body = flake[at..].split_once('[').expect("a list").1;
    let list = body.split_once(']').expect("the list ends").0;
    list.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// The directories under `app/` of the workspace crates a wasm32 build of `roots` compiles; a
/// build script counts and a test-only dependency does not.
fn closure(roots: &BTreeSet<String>) -> BTreeSet<String> {
    let out = Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--offline"])
        .args([
            "--filter-platform",
            "wasm32-unknown-unknown",
            "--manifest-path",
        ])
        .arg(repo().join("app/Cargo.toml"))
        .output()
        .expect("cargo metadata runs");
    assert!(out.status.success(), "cargo metadata: {out:?}");
    let metadata: serde_json::Value = serde_json::from_slice(&out.stdout).expect("it parses");
    let text = |v: &serde_json::Value| v.as_str().expect("a string").to_owned();
    let mut todo: Vec<String> = metadata["packages"]
        .as_array()
        .expect("packages")
        .iter()
        .filter(|p| roots.contains(&text(&p["name"])))
        .map(|p| text(&p["id"]))
        .collect();
    let mut seen: BTreeSet<String> = todo.iter().cloned().collect();
    while let Some(id) = todo.pop() {
        let node = metadata["resolve"]["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .find(|n| text(&n["id"]) == id)
            .expect("a node");
        for dep in node["deps"].as_array().expect("deps") {
            let compiled = dep["dep_kinds"]
                .as_array()
                .expect("kinds")
                .iter()
                .any(|kind| kind["kind"] != "dev");
            if compiled && seen.insert(text(&dep["pkg"])) {
                todo.push(text(&dep["pkg"]));
            }
        }
    }
    metadata["packages"]
        .as_array()
        .expect("packages")
        .iter()
        .filter(|p| p["source"].is_null() && seen.contains(&text(&p["id"])))
        .filter_map(|p| {
            let manifest = text(&p["manifest_path"]);
            let dir = std::path::Path::new(&manifest).parent()?.file_name()?;
            Some(dir.to_string_lossy().into_owned())
        })
        .collect()
}

#[test]
fn wasm_sources_hold_the_library_crates_the_modules_depend_on_and_no_others() {
    let flake = std::fs::read_to_string(repo().join("flake.nix")).expect("flake.nix reads");
    let roots: BTreeSet<String> = flake
        .lines()
        .filter_map(|line| line.trim().strip_prefix("package = \""))
        .filter_map(|rest| Some(rest.split_once('"')?.0.to_owned()))
        .collect();
    assert!(!roots.is_empty(), "flake.nix names no browser module");
    let needed = closure(&roots);
    let outside: BTreeSet<String> = nix_list(&flake, "libraryCrates")
        .difference(&needed)
        .cloned()
        .collect();
    assert_eq!(
        outside,
        nix_list(&flake, "outsideWasm"),
        "outsideWasm is the library crates that {roots:?} do not depend on"
    );
}
