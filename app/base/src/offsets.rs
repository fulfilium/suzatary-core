//! The owner's clock as offsets from UTC read by the browser (`web/src/app/time.ts`), so a
//! browser module links no zone database. An instant older than the oldest offset reads at that
//! offset.

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime};
use prodrome_json::FromJson;
use serde::Deserialize;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, FromJson, TS)]
pub struct Offset {
    /// Epoch milliseconds.
    #[ts(type = "number")]
    pub from: i64,
    /// Minutes east of UTC.
    pub minutes: i32,
}

/// RFC 3339, or a naive UTC time with `T` or a space.
#[must_use]
pub fn parsed(at: &str) -> Option<NaiveDateTime> {
    DateTime::parse_from_rfc3339(at)
        .map(|t| t.naive_utc())
        .or_else(|_| NaiveDateTime::parse_from_str(at, "%Y-%m-%dT%H:%M:%S%.f"))
        .or_else(|_| NaiveDateTime::parse_from_str(at, "%Y-%m-%d %H:%M:%S%.f"))
        .ok()
}

/// Minutes east of UTC at `ms`, epoch milliseconds.
#[must_use]
pub fn minutes_at(offsets: &[Offset], ms: i64) -> i32 {
    offsets
        .iter()
        .take_while(|o| o.from <= ms)
        .last()
        .or(offsets.first())
        .map_or(0, |o| o.minutes)
}

/// What the owner's clock on the wall reads at the UTC instant `t`.
#[must_use]
pub fn wall(offsets: &[Offset], t: NaiveDateTime) -> NaiveDateTime {
    t + Duration::minutes(minutes_at(offsets, t.and_utc().timestamp_millis()).into())
}

/// The owner's day an instant falls on; `None` for one that does not parse.
#[must_use]
pub fn day(offsets: &[Offset], at: &str) -> Option<NaiveDate> {
    parsed(at).map(|t| wall(offsets, t).date())
}

/// A day in English words, `Monday 14 September`: chrono's names, so no locale moves them.
#[must_use]
pub fn day_words(day: NaiveDate) -> String {
    day.format("%A %-d %B").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The days the conversation scenes draw above their rounds.
    #[test]
    fn a_day_reads_as_the_scenes_show_it() {
        let words = |d: &str| day_words(crate::day::parse_day(d).unwrap());
        assert_eq!(words("2026-09-14"), "Monday 14 September");
        assert_eq!(words("2026-09-15"), "Tuesday 15 September");
        assert_eq!(words("2026-01-01"), "Thursday 1 January");
        assert_eq!(words("2024-02-29"), "Thursday 29 February");
        assert_eq!(words("2026-12-06"), "Sunday 6 December");
    }
}
