//! Every integration test of this crate as one binary; a file under `tests/` that is not a
//! module here, or a target of its own in `Cargo.toml`, does not run, and `suites.rs` in the
//! cli's tests fails when one is missing.

#[path = "cache.rs"]
mod cache;
#[path = "calls.rs"]
mod calls;
#[path = "compact_cache.rs"]
mod compact_cache;
#[path = "context_cost.rs"]
mod context_cost;
#[path = "filed.rs"]
mod filed;
#[path = "held_values.rs"]
mod held_values;
#[path = "letters.rs"]
mod letters;
#[path = "mailbox.rs"]
mod mailbox;
#[path = "model_port.rs"]
mod model_port;
#[path = "sent.rs"]
mod sent;
#[path = "surface.rs"]
mod surface;
#[path = "triage_cards.rs"]
mod triage_cards;
#[path = "triage_memory.rs"]
mod triage_memory;
