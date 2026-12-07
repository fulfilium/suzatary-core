//! The merge train's typed program. `scripts/train.sh` calls it for each verb it has handed over:
//! the verdict table (`train table read`), the nightly gate, the poller of core's merge queue
//! (`train live`) and every status it posts through the door (`outbound`).
#![forbid(unsafe_code)]

pub mod admitted;
pub mod bisect;
pub mod command;
pub mod context;
pub mod data;
pub(crate) mod entries;
pub mod error;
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
pub mod row;
pub mod scratch;
pub(crate) mod settings;
pub mod supervisor;
pub mod table;
pub mod verbs;

pub use command::Command;
pub use error::Error;
pub use half::Half;
pub use outcome::{Ended, Outcome};
pub use reading::Reading;
pub use row::Row;
pub use table::{Scope, Seen, Table};
