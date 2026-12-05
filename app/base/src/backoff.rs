//! The wait before trying again: `first` after one failure, doubled by each failure that follows,
//! never past `most`.

use std::time::Duration;

/// The wait after `failures` failures in a row, the first being 0 failures before it.
#[must_use]
pub fn wait(first: Duration, most: Duration, failures: u32) -> Duration {
    first.saturating_mul(1u32 << failures.min(31)).min(most)
}

/// The wait for the failure that follows `failures` others, and the count with it included.
#[must_use]
pub fn failed(first: Duration, most: Duration, failures: u32) -> (Duration, u32) {
    (wait(first, most, failures), failures.saturating_add(1))
}
