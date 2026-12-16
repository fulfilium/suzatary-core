//! The plan: the work of every store a deployment reads, as one list ([`listed`]), each task
//! ordered by its reading under the waits ([`waits`]), each wait read by one rule ([`wait`]). A
//! task is priced by the situations it moves ([`priced`]); a replay reads the list at an instant
//! ([`replay`]).

#![forbid(unsafe_code)]

pub mod came_true;
pub mod gapped;
pub mod grouped;
pub mod ledger;
pub mod listed;
pub mod measured;
pub mod priced;
pub mod replay;
pub mod tally;
pub mod trial;
pub mod wait;
pub mod waits;
