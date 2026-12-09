//! The plan: the work of every store a deployment reads, as one list ([`listed`]), each task
//! ordered by its reading under the waits ([`waits`]), each wait read by one rule ([`wait`]). A
//! store that declares its [`objectives`] gives each of its tasks the price under them as its
//! own reading.

#![forbid(unsafe_code)]

pub mod listed;
pub mod objectives;
pub mod wait;
pub mod waits;
