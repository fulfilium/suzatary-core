//! A page draws a button, a text field or a list with the `components` piece, never as a raw element.
//! Read from the source: a drawn tree carries no mark of who built a node, and a raw head is
//! written exactly where it is drawn. `KNOWN` is what still stands; it may only shrink.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// (page, element, raw heads still written there).
const KNOWN: &[(&str, &str, usize)] = &[
    ("answer", "Button", 1),
    ("card", "Button", 5),
    ("card", "Ul", 2),
    ("chrome", "Button", 1),
    ("composer", "Button", 4),
    ("conversation", "Button", 14),
    ("mail", "Button", 1),
    ("mail", "Ul", 1),
    ("memory", "Button", 1),
    ("memory", "Ul", 1),
    ("message", "Ul", 1),
    ("needsyou", "Button", 1),
    ("palette", "Button", 1),
    ("palette", "Input", 1),
    ("releases", "Ul", 1),
    ("secretary", "Button", 5),
    ("settings", "Button", 4),
    ("settings", "Ul", 1),
    ("todo", "Button", 6),
    ("todo", "Ul", 8),
    ("todoparts", "Ul", 1),
    ("todos", "Button", 4),
];

/// Inputs that are no text field: `components` has no piece for them.
const OTHER_INPUTS: &[&str] = &["\"file\"", "\"range\"", "\"number\""];

fn heads(line: &str) -> Vec<&'static str> {
    let mut found = Vec::new();
    for (opening, close) in [("view! {", None), ("el(Tag::", Some(')'))] {
        for (at, _) in line.match_indices(opening) {
            let rest = &line[at + opening.len()..];
            let name: String = match close {
                None => rest
                    .trim_start()
                    .chars()
                    .take_while(|c| c.is_alphanumeric())
                    .collect(),
                Some(end) => rest.chars().take_while(|c| *c != end).collect(),
            };
            let element = match name.as_str() {
                "Button" => "Button",
                "Textarea" => "Textarea",
                "Ul" => "Ul",
                "Input"
                    if !OTHER_INPUTS
                        .iter()
                        .any(|kind| line.contains(&format!("Type => {kind}"))) =>
                {
                    "Input"
                }
                _ => continue,
            };
            found.push(element);
        }
    }
    found
}

fn sources(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .expect("a directory of the pages' source")
        .flat_map(|entry| {
            let path = entry.expect("a directory entry").path();
            match path.extension() {
                Some(e) if e == "rs" => vec![path],
                _ if path.is_dir() => sources(&path),
                _ => Vec::new(),
            }
        })
        .collect()
}

fn raw_heads() -> BTreeMap<(String, &'static str), usize> {
    let src = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src"));
    let mut counts = BTreeMap::new();
    for path in sources(src) {
        let page = path
            .strip_prefix(src)
            .expect("a file of the pages")
            .with_extension("")
            .to_string_lossy()
            .into_owned();
        let text = fs::read_to_string(&path).expect("a page's source");
        for line in text.lines().take_while(|l| *l != "#[cfg(test)]") {
            for element in heads(line) {
                *counts.entry((page.clone(), element)).or_default() += 1;
            }
        }
    }
    counts
}

#[test]
fn a_page_draws_no_raw_piece_beyond_the_known_table() {
    let known: BTreeMap<(String, &str), usize> = KNOWN
        .iter()
        .map(|(page, element, n)| ((page.to_string(), *element), *n))
        .collect();
    let found = raw_heads();
    let mut wrong = Vec::new();
    for (key, n) in &found {
        match known.get(key) {
            None => wrong.push(format!(
                "{} draws {n} raw {}: use the components piece",
                key.0, key.1
            )),
            Some(k) if n > k => wrong.push(format!(
                "{} draws {n} raw {}, KNOWN holds {k}",
                key.0, key.1
            )),
            Some(k) if n < k => wrong.push(format!(
                "{} draws {n} raw {}: lower its KNOWN entry from {k}",
                key.0, key.1
            )),
            Some(_) => {}
        }
    }
    for (key, k) in &known {
        if !found.contains_key(key) {
            wrong.push(format!(
                "{} no longer draws a raw {}: drop its KNOWN entry ({k})",
                key.0, key.1
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
