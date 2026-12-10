//! The plan: the work of every store a deployment reads, as one list ([`listed`]), each task
//! ordered by its reading under the waits ([`waits`]), each wait read by one rule ([`wait`]). A
//! store whose todos hold its [`objectives`] gives each task they reach the price under them as its
//! own reading.

#![forbid(unsafe_code)]

pub mod grouped;
pub mod listed;
pub mod migration;
pub mod objectives;
pub mod plan_value;
pub mod wait;
pub mod waits;
