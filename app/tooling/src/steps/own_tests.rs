//! The test files only their own step reads, read off the checkout: cargo and the web's runner know
//! which files are tests, and a program that reads one of them has to name it.

use super::spec::under;
use super::table::BUILT_TESTS;
use crate::Error;
use std::collections::BTreeSet;
use std::path::Path;

/// The entry of a member's `tests/`, its counterexamples or the web's unit test that holds `path`.
fn entry(path: &str) -> Option<String> {
    let parts: Vec<&str> = path.split('/').collect();
    match parts[..] {
        ["app", member, "tests", entry, ..] => Some(format!("app/{member}/tests/{entry}")),
        ["app", member, "proptest-regressions", ..] => {
            Some(format!("app/{member}/proptest-regressions"))
        }
        ["web", "test", file] if file.ends_with(".test.ts") => Some(path.to_owned()),
        _ => None,
    }
}

/// Whether a build of the web runs `path`.
fn built_test(path: &str) -> bool {
    BUILT_TESTS.iter().any(|dir| under(path, dir))
}

/// Whether the code of `path` can name a file that a build, a script or a scene reads. The gate's
/// table names tests to declare them, and reads none.
fn names_files(path: &str) -> bool {
    let program = match path.split('/').collect::<Vec<_>>()[..] {
        ["app", _, "src", ..] | ["app", _, "build.rs"] | ["flake.nix"] => true,
        [top, ..] => ["web", "scripts", "nix"].contains(&top),
        [] => false,
    };
    built_test(path) || (program && entry(path).is_none() && !under(path, "app/tooling/src/steps"))
}

/// Each name that follows `tests/` or `test/` in a line of `text` that is not a comment.
fn named(text: &str) -> impl Iterator<Item = &str> {
    let comment = |line: &&str| {
        let line = line.trim_start();
        ["//", "# ", "* ", "/*"].iter().any(|c| line.starts_with(c))
    };
    let code = text.lines().filter(move |line| !comment(line));
    let places = code.flat_map(|line| ["tests/", "test/"].map(|dir| (line, dir)));
    places.flat_map(|(line, dir)| {
        line.match_indices(dir).map(move |(at, _)| {
            let rest = &line[at + dir.len()..];
            let end = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || "_-.".contains(c)))
                .unwrap_or(rest.len());
            rest[..end].trim_end_matches('.')
        })
    })
}

/// The entries of `tracked` that no program's code names, by their file name or its stem.
pub(super) fn of(root: &Path, tracked: &[String]) -> Result<Vec<String>, Error> {
    let mut names: BTreeSet<String> = BTreeSet::new();
    for path in tracked.iter().filter(|p| names_files(p)) {
        let at = root.join(path);
        // A symlink to a directory and a file a dirty checkout lacks hold no text.
        if !at.is_file() {
            continue;
        }
        let bytes = std::fs::read(&at).map_err(|source| Error::Io { path: at, source })?;
        names.extend(named(&String::from_utf8_lossy(&bytes)).map(str::to_owned));
    }
    let is_named = |entry: &str| {
        let file = entry.rsplit('/').next().unwrap_or(entry);
        let stem = [".rs", ".ts"].iter().find_map(|end| file.strip_suffix(end));
        names.contains(file) || stem.is_some_and(|stem| names.contains(stem))
    };
    let entries: BTreeSet<String> = tracked.iter().filter_map(|p| entry(p)).collect();
    Ok(entries
        .into_iter()
        .filter(|e| !built_test(e) && !is_named(e))
        .collect())
}
