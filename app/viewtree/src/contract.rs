//! The types a host and a program exchange, as TypeScript: what `web/src/host` and the painter
//! read, generated from the Rust and written by `tests/contract.rs`.

use crate::{Answer, Handle, Owing, Scroll, SubPatch, Text, Verdict, Verdicts, kit::Reading};
use ts_rs::TS;

/// Each declaration, which names no type but those that follow it or its own parameters.
fn declared() -> [String; 9] {
    [
        Handle::decl(),
        SubPatch::<String, String>::decl(),
        Reading::<String>::decl(),
        Verdict::decl(),
        Owing::decl(),
        Verdicts::decl(),
        Text::decl(),
        Answer::<Text>::decl(),
        Scroll::decl(),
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
        "// GENERATED FROM app/viewtree BY `cargo test -p viewtree --features host --test contract`. DO NOT EDIT.\n",
    );
    for decl in declared() {
        out.push_str("\nexport ");
        out.push_str(&decl);
        if !decl.ends_with(';') {
            out.push(';');
        }
        out.push('\n');
    }
    out.push_str(&crate::patch::typescript());
    out
}

/// Whether this module declares the type that `decl` declares, so a program's own contract does not
/// declare it again.
#[must_use]
pub fn declares(decl: &str) -> bool {
    declared().iter().any(|d| name_of(d) == name_of(decl))
}
