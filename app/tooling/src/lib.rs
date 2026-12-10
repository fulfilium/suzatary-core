//! The merge train's typed program. `scripts/train.sh` calls it for each verb it has handed over:
//! the nightly gate, the poller of core's merge queue (`train live`), every status it posts through
//! the door (`outbound`), and the operator's and the publication's verbs (`core_settings`,
//! `unserved`, `adopt_signatures`, `release`).
#![forbid(unsafe_code)]

pub mod admitted;
pub mod adopt_signatures;
pub mod bisect;
pub mod command;
pub mod context;
pub mod core_settings;
pub mod data;
pub mod data_push;
pub mod data_tree;
pub(crate) mod deployed;
pub(crate) mod entries;
pub mod error;
#[cfg(test)]
mod fixture;
pub mod gate;
pub mod gate_run;
pub mod gating;
pub mod git;
pub(crate) mod github;
pub mod half;
pub mod instant;
mod job_log;
pub(crate) mod leak;
pub mod live;
pub mod lock;
pub mod matcher;
pub mod oid;
pub(crate) mod outbound;
pub mod outcome;
pub(crate) mod poll;
pub mod process;
pub mod public_tree;
pub(crate) mod queue;
pub mod reading;
pub mod release;
mod report;
pub mod row;
pub mod scratch;
pub(crate) mod settings;
pub mod steps;
pub mod supervisor;
pub mod table;
pub mod unserved;
pub mod verbs;

pub use command::Command;
pub use error::Error;
pub use half::Half;
pub use outcome::{Ended, Outcome};
pub use reading::Reading;
pub use row::Row;
pub use table::{Scope, Seen, Table};
