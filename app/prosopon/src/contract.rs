//! The types a program and its host exchange, as TypeScript, with the application's types as
//! parameters: what `web/src/prosopon` reads, generated from the Rust and written by
//! `tests/contract.rs`.

use ts_rs::TS;
use viewtree::Text;

use crate::{Behind, Effect, Input, Never, Nothing, Reply, Sub};

/// Each declaration, which names no type but those that follow it, its own parameters and the
/// view tree's.
fn declared() -> [String; 7] {
    [
        Never::decl(),
        Behind::decl(),
        Nothing::decl(),
        Reply::<String, String>::decl(),
        Sub::<String, String>::decl(),
        Effect::<String, Never, Never>::decl(),
        Input::<Never, String, String, String, Text>::decl(),
    ]
}

/// The name a declaration gives its type, as `type Name<…> = …`.
fn name_of(decl: &str) -> &str {
    let after = decl.strip_prefix("type ").unwrap_or(decl);
    after
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .next()
        .unwrap_or("")
}

/// The module's text.
#[must_use]
pub fn typescript() -> String {
    let mut out = String::from(
        "// GENERATED FROM app/prosopon BY `cargo test -p prosopon --test contract`. DO NOT EDIT.\nimport type { Answer, Reading, Scroll } from \"./viewtree\"\n",
    );
    for decl in declared() {
        out.push_str("\nexport ");
        out.push_str(&decl);
        if !decl.ends_with(';') {
            out.push(';');
        }
        out.push('\n');
    }
    out
}

/// Whether this module declares the type that `decl` declares, so an application's own contract
/// does not declare it again.
#[must_use]
pub fn declares(decl: &str) -> bool {
    declared().iter().any(|d| name_of(d) == name_of(decl))
}
