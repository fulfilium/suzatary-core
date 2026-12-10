//! The templates that turn values into HTML, and the names of the code every key is made from.
//!
//! A rendered value is kept by (its template's function, its value's name), on the box and in a
//! tab alike ([`crate::template`]), so a change to its code is a new function, never a second
//! value under an old name.

use std::sync::LazyLock;

use prodrome_data::event::Hash;
use prodrome_memo as memo;
use schemars::JsonSchema;
use serde::Serialize;

use crate::template::{Checked, Kept, Library, Output, Template, named};
use suzatary_base::answer::Renderable;

/// The typesetter every template compiles with: typst's version and a hash of the sources of the
/// Prodrome's `prodrome-typst-wasm`. `the_typesetter_is_the_typst_and_typst_wasm_cargo_links` fails
/// when a pin changes either, and prints the string to write.
pub(crate) const LINKED: &str = "typst 0.15.1, prodrome-typst-wasm sources 1070e5b7774d7fee3dce8a5615d1ea3ce3a0d40dcb649617aadd9f4d938dae1a";

/// [`LINKED`]'s name, which every template's function and the closed world's answers carry.
pub(crate) static TYPESETTER: LazyLock<Hash> = LazyLock::new(|| named(LINKED));

/// The tripwire's code: what a document must pass to be kept or written.
pub(crate) static TRIPWIRE: LazyLock<Hash> =
    LazyLock::new(|| named(include_str!("../../base/src/tripwire.rs")));

/// How a compiled document becomes the body that is kept ([`suzatary_base::narrowing`]): named by its
/// code and the tripwire's, so an edit to either is a new function.
pub(crate) static NARROWING: LazyLock<Hash> = LazyLock::new(|| {
    memo::name(
        b"suzatary: narrowing",
        [
            &named(include_str!("../../base/src/narrowing.rs")),
            &*TRIPWIRE,
        ],
    )
});

/// The closed world's answer to a lone text, its refusal included.
pub static CLOSED: LazyLock<Hash> =
    LazyLock::new(|| memo::name(b"suzatary: the closed world's answer", [&*TYPESETTER]));

/// Markup a trusted writer typed: a todo's field, a saved briefing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Markup {
    pub source: suzatary_base::escape::Escaped,
}

/// A confirmed text's markup, compiled in the closed world.
pub static MARKUP: Template<Markup> = Template::new(
    "/markup.typ",
    &[("/markup.typ", include_str!("rendering/markup.typ"))],
    Library::Closed,
    Output::Body,
    Kept::Disk,
    &[],
);

/// An answer block, compiled in the closed world. Named by the code that splits an answer into
/// blocks too, since a device finds the blocks of erased words by splitting them again. Named also
/// by the box's record of whose words each kept block copies (`suzatary_io_typeset::copies`): a
/// block kept before that record has none, so it is kept under another function, and it goes.
pub static ANSWER: Template<Renderable> = Template::new(
    "/answer.typ",
    &[("/answer.typ", include_str!("rendering/answer.typ"))],
    Library::Closed,
    Output::Body,
    Kept::Disk,
    &[
        include_str!("../../base/src/answer.rs"),
        "a kept block is recorded as a copy of each slot it was read from",
    ],
);

/// The functions whose values are kept beyond a process, on the box's disk and on a device. A
/// value kept under any other was named by another build, whose names an erasure in this one
/// never computes, so neither replica keeps it.
#[must_use]
pub fn kept() -> [&'static Hash; 2] {
    [MARKUP.function(), ANSWER.function()]
}

pub static CALENDAR: Template<crate::reading::CalendarPage> = Template::new(
    "/calendar.typ",
    &[
        ("/calendar.typ", include_str!("rendering/calendar.typ")),
        ("/page.typ", include_str!("rendering/page.typ")),
    ],
    Library::Open,
    Output::Body,
    Kept::Process,
    &[],
);

/// The recorded decisions, the whole document, in the closed world, since a body is a writer's
/// markup.
pub static DECISIONS: Template<crate::decisions::DecisionsPage> = Template::new(
    "/decisions.typ",
    &[("/decisions.typ", include_str!("rendering/decisions.typ"))],
    Library::Closed,
    Output::Document,
    Kept::Nowhere,
    &[],
);

/// A store's open list as a static page; every datum is data.
pub static TODOS: Template<crate::pages::TodosPage> = Template::new(
    "/todos.typ",
    &[
        ("/todos.typ", include_str!("rendering/todos.typ")),
        ("/page.typ", include_str!("rendering/page.typ")),
        ("/priority.typ", include_str!("rendering/priority.typ")),
    ],
    Library::Open,
    Output::Body,
    Kept::Nowhere,
    &[],
);

/// One todo of a store as a static page. It evaluates no writer's markup, so it reads the whole
/// library: a field's drawing is set into it after its compile (`pages::Field`).
pub static TODO: Template<crate::pages::TodoPage> = Template::new(
    "/todo.typ",
    &[
        ("/todo.typ", include_str!("rendering/todo.typ")),
        ("/priority.typ", include_str!("rendering/priority.typ")),
    ],
    Library::Open,
    Output::Body,
    Kept::Nowhere,
    &[],
);

/// Every template, for the build to compile against its type's examples.
#[must_use]
pub fn all() -> [&'static dyn Checked; 6] {
    [&MARKUP, &ANSWER, &CALENDAR, &DECISIONS, &TODOS, &TODO]
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use super::{LINKED, memo};

    fn sources(dir: &Path, files: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("a source directory reads") {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                sources(&path, files);
            } else {
                files.push(path);
            }
        }
    }

    fn output(command: &mut Command) -> Vec<u8> {
        command.output().expect("the command runs").stdout
    }

    #[test]
    fn the_typesetter_is_the_typst_and_typst_wasm_cargo_links() {
        let rustc = String::from_utf8(output(Command::new("rustc").arg("-vV"))).expect("text");
        let host = rustc
            .lines()
            .find_map(|line| line.strip_prefix("host: "))
            .expect("rustc names its host");
        let metadata: serde_json::Value = serde_json::from_slice(&output(
            Command::new(env!("CARGO"))
                .args(["metadata", "--format-version", "1", "--locked", "--offline"])
                .args(["--filter-platform", host]),
        ))
        .expect("cargo metadata prints JSON");
        let package = |name: &str| {
            metadata["packages"]
                .as_array()
                .and_then(|all| all.iter().find(|p| p["name"] == name))
                .unwrap_or_else(|| panic!("the workspace links {name}"))
        };
        let manifest = package("prodrome-typst-wasm")["manifest_path"]
            .as_str()
            .expect("a manifest path");
        let src = Path::new(manifest)
            .parent()
            .expect("a directory")
            .join("src");
        let mut files = Vec::new();
        sources(&src, &mut files);
        files.sort();
        let mut namer = memo::Namer::new(b"prodrome-typst-wasm sources");
        for file in &files {
            let mut own = format!("{}\n", file.strip_prefix(&src).expect("in src").display());
            own.push_str(&std::fs::read_to_string(file).expect("a source file reads"));
            namer.child(&memo::name(own.as_bytes(), []));
        }
        let linked = format!(
            "typst {}, prodrome-typst-wasm sources {}",
            package("typst")["version"].as_str().expect("a version"),
            namer.finish().to_hex()
        );
        assert_eq!(LINKED, linked, "set rendering::LINKED to {linked:?}");
    }
}
