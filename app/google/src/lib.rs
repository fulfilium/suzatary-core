//! The calendar's vocabulary: what a `source` plugin learned of the owner's calendars, and what an
//! event to insert holds.

#![forbid(unsafe_code)]

pub mod calendar;

#[cfg(any(test, feature = "nothing"))]
#[path = "../tests/support/nothing.rs"]
mod nothing;
