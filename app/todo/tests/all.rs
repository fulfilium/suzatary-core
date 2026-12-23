//! Every integration test of this crate as one binary: one link of the whole
//! application instead of one per file. Each file stays where it was and reads
//! as it did on its own; a file under `tests/` that is not a module here, or a
//! target of its own in `Cargo.toml`, does not run, and `suites.rs` in the
//! cli's tests fails when one is missing.

#[path = "decisions_schema.rs"]
mod decisions_schema;
#[path = "edits.rs"]
mod edits;
#[path = "members.rs"]
mod members;
#[path = "moves.rs"]
mod moves;
#[path = "tree.rs"]
mod tree;
