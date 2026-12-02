//! What each step of the merge gate runs of `scripts/` (`runs` in `scripts/merge-gate.sh`): a step
//! that reads only part of `scripts/` names every script its command can reach, so a change to
//! another script leaves its pass kept and its lane skipped.

use super::gate_list::steps;
use super::repo;
use std::collections::{BTreeMap, BTreeSet};

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// A file's lines but its comments, which `comment` starts.
fn code(text: &str, comment: &str) -> String {
    let after = format!(" {comment}");
    text.lines()
        .filter(|line| !line.trim_start().starts_with(comment))
        .map(|line| line.split(&after).next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The files directly under `scripts/`.
fn scripts() -> BTreeSet<String> {
    std::fs::read_dir(repo().join("scripts"))
        .expect("scripts/")
        .flatten()
        .filter(|entry| entry.path().is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect()
}

/// Whether `code` holds `word` with no name character beside it.
fn mentions(code: &str, word: &str) -> bool {
    let part = |c: char| c.is_ascii_alphanumeric() || "_.-".contains(c);
    code.match_indices(word).any(|(at, _)| {
        !code[..at].chars().next_back().is_some_and(part)
            && !code[at + word.len()..].chars().next().is_some_and(part)
    })
}

/// The scripts `code` names.
fn named(code: &str, scripts: &BTreeSet<String>) -> BTreeSet<String> {
    scripts
        .iter()
        .filter(|s| mentions(code, s))
        .cloned()
        .collect()
}

/// The functions `scripts/merge-gate.sh` defines, by name: `<name>() {` or `<name>() (`, to the
/// line that closes it, or one line that closes itself.
fn functions(gate: &str) -> BTreeMap<String, String> {
    let lines: Vec<&str> = gate.lines().collect();
    let mut out = BTreeMap::new();
    for (at, line) in lines.iter().enumerate() {
        let Some((name, rest)) = line.split_once("() ") else {
            continue;
        };
        let close = match rest.chars().next() {
            Some('{') => "}",
            Some('(') => ")",
            _ => continue,
        };
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        let body = if rest.len() > 1 && rest.trim_end().ends_with(close) {
            (*line).to_owned()
        } else {
            let end = lines[at..]
                .iter()
                .position(|l| *l == close)
                .unwrap_or_else(|| panic!("{name} ends"));
            lines[at..at + end].join("\n")
        };
        out.insert(name.to_owned(), code(&body, "#"));
    }
    out
}

/// The scripts a step's command reaches: the gate's functions it calls and those call, the
/// scripts any of them names, and what those name in turn (a script runs apart from the gate, so
/// it calls none of its functions); the gate's text it reached, and all it reached.
fn reach(
    command: &str,
    functions: &BTreeMap<String, String>,
    scripts: &BTreeSet<String>,
) -> (BTreeSet<String>, String, String) {
    let mut gate = command.to_owned();
    let mut called = BTreeSet::new();
    while let Some(f) = functions
        .keys()
        .find(|f| !called.contains(*f) && mentions(&gate, f))
    {
        called.insert(f.clone());
        gate.push('\n');
        gate.push_str(&functions[f]);
    }
    let mut text = gate.clone();
    let mut reached = BTreeSet::new();
    while let Some(s) = named(&text, scripts)
        .into_iter()
        .find(|s| !reached.contains(s))
    {
        text.push('\n');
        text.push_str(&code(&read(&format!("scripts/{s}")), "#"));
        reached.insert(s);
    }
    (reached, gate, text)
}

/// The scripts flake.nix and nix/ read, each by a path literal (`./scripts/<name>` in the one,
/// `../scripts/<name>` in the other): what a Nix output may be built from.
fn nix_named(scripts: &BTreeSet<String>) -> BTreeSet<String> {
    let mut texts = vec![code(&read("flake.nix"), "#").replace("./scripts/", " scripts/ ")];
    for entry in std::fs::read_dir(repo().join("nix"))
        .expect("nix/")
        .flatten()
    {
        let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
        texts.push(code(&text, "#").replace("../scripts/", " scripts/ "));
    }
    texts
        .iter()
        .flat_map(|t| t.split(" scripts/ ").skip(1))
        .flat_map(|after| named(after.split_whitespace().next().unwrap_or_default(), scripts))
        .collect()
}

/// A step that reads part of `scripts/` names each script its command reaches, and each script
/// the flake names when it builds a Nix output; the gate's own, what it sources and the units'
/// tool, every step reads. A step that runs cargo reads all of `scripts/`, which the Rust sources
/// name nearly whole (the guards of `merge_gate.rs` hold them to their steps' reads).
#[test]
fn merge_gate_a_step_names_every_script_it_runs() {
    let gate = read("scripts/merge-gate.sh");
    let scripts = scripts();
    let functions = functions(&gate);
    let own: BTreeSet<String> = gate
        .lines()
        .filter_map(|l| {
            l.trim()
                .strip_prefix(". \"$root/scripts/")?
                .strip_suffix('"')
        })
        .map(str::to_owned)
        .chain(["merge-gate.sh", "gate-units.mjs"].map(str::to_owned))
        .collect();
    let nix = nix_named(&scripts);
    let steps = steps();
    let parted: Vec<_> = steps.iter().filter(|s| !s.but().is_empty()).collect();
    assert!(
        parted.len() >= 8,
        "the web, e2e and Nix steps read part of scripts/"
    );
    let mut lost = Vec::new();
    for step in parted {
        let declared: BTreeSet<&str> = step
            .but()
            .into_iter()
            .filter_map(|p| p.strip_prefix("scripts/"))
            .collect();
        for s in &own {
            assert!(
                declared.contains(s.as_str()),
                "{} reads the gate's {s}",
                step.name
            );
        }
        let (mut reached, gate, text) = reach(&step.command, &functions, &scripts);
        if ["nix build", "nix eval", "nix_out", "nix_held"]
            .iter()
            .any(|n| text.contains(n))
        {
            reached.extend(nix.iter().cloned());
        }
        assert!(
            !mentions(&gate, "cargo") && !mentions(&gate, "cargo_app"),
            "{} runs cargo, so it reads all of scripts/",
            step.name
        );
        lost.extend(
            reached
                .iter()
                .filter(|s| !declared.contains(s.as_str()))
                .map(|s| format!("{} runs {s}", step.name)),
        );
    }
    assert!(
        lost.is_empty(),
        "name these in the step's entry of `runs` in scripts/merge-gate.sh: {lost:?}"
    );
}
