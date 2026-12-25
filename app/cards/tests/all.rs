//! Every integration test of this crate as one binary: a file under `tests/` that
//! is not a module here, or a target of its own in `Cargo.toml`, does not run, and
//! `suites.rs` in the cli's tests fails when one is missing.

#[path = "failing.rs"]
mod failing;
#[path = "fixes.rs"]
mod fixes;
#[path = "noticed.rs"]
mod noticed;
#[path = "push_object.rs"]
mod push_object;
#[path = "settings_overview.rs"]
mod settings_overview;
#[path = "settled.rs"]
mod settled;
#[path = "undo.rs"]
mod undo;
