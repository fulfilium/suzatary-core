//! The span of time the calendar is read over.

use chrono::{Duration, NaiveDateTime};

/// The span a sync reads: a week back, for what just happened, and ninety days ahead.
#[must_use]
pub fn window(now: NaiveDateTime) -> (NaiveDateTime, NaiveDateTime) {
    (now - Duration::days(7), now + Duration::days(90))
}
