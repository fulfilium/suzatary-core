//! The merge train's typed program, the binary `train`: the verbs README.md lists.
#![forbid(unsafe_code)]

mod admitted;
mod adopt_signatures;
mod command;
pub mod context;
pub mod core_settings;
pub mod data;
pub mod data_push;
pub mod data_tree;
mod deploy;
mod deployed;
mod error;
#[cfg(test)]
mod fixture;
pub mod gate;
mod gate_run;
mod git;
mod half;
pub mod instant;
mod job_log;
mod journeys;
mod lock;
pub mod oid;
mod outcome;
mod plugins;
mod process;
mod reading;
mod release;
mod report;
mod row;
mod scratch;
pub mod steps;
pub mod supervisor;
pub mod system;
mod table;
mod unserved;
mod verbs;

pub use command::main;
pub use error::Error;
pub use half::Half;
pub use outcome::{Ended, Outcome};
pub use reading::Reading;
pub use row::Row;
pub use table::Table;
