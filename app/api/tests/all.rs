//! Every integration test of this crate as one binary: one link of the whole
//! application instead of one per file. Each file stays where it was; a file
//! under `tests/` that is not a module here, or a target of its own in
//! `Cargo.toml`, does not run, and `suites.rs` in the cli's tests fails when one
//! is missing. Four modules are the world the lines' laws state themselves
//! through: `kit` (instants, entries, the box's clock), `verdict` (the one check
//! of what a door said), `door` (a post built in a line and handed to the lines'
//! rule) and `scene` (a box and its tabs).

#[path = "ask_rule.rs"]
mod ask_rule;
#[path = "asked_again.rs"]
mod asked_again;
#[path = "chain_acceptance.rs"]
mod chain_acceptance;
#[path = "door.rs"]
mod door;
#[path = "door_findings.rs"]
mod door_findings;
#[path = "frontiers.rs"]
mod frontiers;
#[path = "held_copies.rs"]
mod held_copies;
#[path = "held_lines.rs"]
mod held_lines;
#[path = "inbox_rule.rs"]
mod inbox_rule;
#[path = "kit.rs"]
mod kit;
#[path = "known_pull.rs"]
mod known_pull;
#[path = "level_account.rs"]
mod level_account;
#[path = "lines_rule.rs"]
mod lines_rule;
#[path = "listed.rs"]
mod listed;
#[path = "loops.rs"]
mod loops;
#[path = "own_lines.rs"]
mod own_lines;
#[path = "pieces.rs"]
mod pieces;
#[path = "route_cost.rs"]
mod route_cost;
#[path = "scene.rs"]
mod scene;
#[path = "sealed_decision.rs"]
mod sealed_decision;
#[path = "sequenced.rs"]
mod sequenced;
#[path = "topics.rs"]
mod topics;
#[path = "transcript.rs"]
mod transcript;
#[path = "verdict.rs"]
mod verdict;
