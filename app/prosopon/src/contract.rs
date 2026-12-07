//! The types a program and its host exchange, as TypeScript, with the application's types as
//! parameters: what `web/src/prosopon` reads, written by `tests/contract.rs`.

use ts_rs::TS;
use viewtree::Text;
use viewtree::contract::{declares_in, module};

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

/// The module's text.
#[must_use]
pub fn typescript() -> String {
    let mut out = module(
        "// GENERATED FROM app/prosopon BY `cargo test -p prosopon --test contract`. DO NOT EDIT.\nimport type { Answer, Reading, Scroll, Verdicts } from \"./viewtree\"\n",
        declared(),
    );
    out.push_str(&crate::verdict::typescript());
    out
}

/// Whether this module declares the type that `decl` declares, so an application's own contract
/// does not declare it again.
#[must_use]
pub fn declares(decl: &str) -> bool {
    declares_in(&declared(), decl)
}
