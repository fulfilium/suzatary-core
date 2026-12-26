//! The binary's modules as a library, so its wiring can be integration-tested.

#![forbid(unsafe_code)]

pub mod commands;
mod declared_health;
pub mod instance;
pub(crate) mod interpreters;
pub use interpreters::Searching;
mod journal;
pub mod mail_cache;
pub mod paths;
pub mod stamp;
pub mod verb;
pub mod wiring;
