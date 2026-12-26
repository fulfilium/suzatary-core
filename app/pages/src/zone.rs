//! A page's readings of the owner's clock, over the offsets `suzatary_base::offsets` reads.

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, NaiveTime};
use prodrome_json::FromJson;
use prosopon::{Slot, answered};
pub use suzatary_base::offsets::Offset;
use suzatary_base::offsets::{minutes_at as offset_at, parsed, wall};

use crate::runtime::Sub;
use viewtree::Answer;

/// `2026-09-04 11:32`; `""` for `""`, and one that does not parse as written
/// (`web/src/view/format.ts`'s `whenOf`).
#[must_use]
pub(crate) fn minute(offsets: &[Offset], at: &str) -> String {
    match parsed(at) {
        _ if at.is_empty() => String::new(),
        Some(t) => suzatary_base::day::instant_text(wall(offsets, t)),
        None => at.to_owned(),
    }
}

/// `11:32 on 2026-09-04`; one that does not parse as written, and the epoch is an unknown time
/// (`format.ts`'s `when`).
#[must_use]
pub(crate) fn when(offsets: &[Offset], at: &str) -> String {
    match parsed(at) {
        Some(t) if t.and_utc().timestamp_millis() == 0 => "an unknown time".to_owned(),
        Some(t) => wall(offsets, t).format("%H:%M on %Y-%m-%d").to_string(),
        None => at.to_owned(),
    }
}

/// Its minute of the owner's day, `11:32`; empty for a time no calendar holds.
#[must_use]
pub(crate) fn clock_ms(offsets: &[Offset], ms: i64) -> String {
    DateTime::from_timestamp_millis(ms).map_or_else(String::new, |t| {
        wall(offsets, t.naive_utc()).format("%H:%M").to_string()
    })
}

#[must_use]
pub(crate) fn when_ms(offsets: &[Offset], ms: i64) -> String {
    match DateTime::from_timestamp_millis(ms) {
        Some(_) if ms == 0 => "an unknown time".to_owned(),
        Some(t) => wall(offsets, t.naive_utc())
            .format("%H:%M on %Y-%m-%d")
            .to_string(),
        None => "an unknown time".to_owned(),
    }
}

/// A day is a date, so no change of offset moves it. A string that is no day is handed back.
#[must_use]
pub(crate) fn shift(day: &str, n: i64) -> String {
    suzatary_base::day::parse_day(day).map_or_else(
        |_| day.to_owned(),
        |d| suzatary_base::day::day_text(d + Duration::days(n)),
    )
}

/// A written instant, naive UTC, read once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd)]
pub(crate) struct Instant(NaiveDateTime);

impl Instant {
    /// `None` for a string that names no instant.
    #[must_use]
    pub(crate) fn of(at: &str) -> Option<Instant> {
        parsed(at).map(Instant)
    }
}

impl FromJson for Instant {
    fn read(at: prodrome_json::At<'_>) -> Result<Instant, prodrome_json::Refused> {
        let said = at.str()?;
        Instant::of(said).ok_or_else(|| {
            prodrome_json::Refused::new(prodrome_json::Problem::Message(format!(
                "not an instant: {said}"
            )))
        })
    }
}

#[must_use]
pub(crate) fn ms(at: &str) -> Option<i64> {
    parsed(at).map(|t| t.and_utc().timestamp_millis())
}

#[must_use]
pub(crate) fn day_ms(offsets: &[Offset], ms: i64) -> NaiveDate {
    wall(offsets, utc_ms(ms)).date()
}

/// The first instant there is, for a time no calendar holds.
#[must_use]
pub(crate) fn utc_ms(ms: i64) -> NaiveDateTime {
    DateTime::from_timestamp_millis(ms).map_or(NaiveDateTime::MIN, |t| t.naive_utc())
}

pub(crate) use suzatary_base::offsets::day;

/// The first instant of the owner's next day, to the minute: when a list's "today" becomes
/// "yesterday".
#[must_use]
pub(crate) fn next_day_ms(offsets: &[Offset], now: i64) -> i64 {
    let today = day_ms(offsets, now);
    let start = (today + Duration::days(1))
        .and_hms_opt(0, 0, 0)
        .unwrap_or(NaiveDateTime::MAX);
    let guess = start.and_utc().timestamp_millis() - i64::from(offset_at(offsets, now)) * 60_000;
    // An offset that changes overnight moves midnight; walk to the minute the day turns.
    (0..=24 * 60)
        .map(|k| guess - 12 * 3_600_000 + k * 60_000)
        .find(|&t| t > now && day_ms(offsets, t) > today)
        .unwrap_or(guess)
}

/// What an open page calls today: the owner's day at the last instant the page heard, which its
/// timer moves on at each midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Today {
    now: i64,
}

impl Today {
    pub(crate) fn at(now: i64) -> Today {
        Today { now }
    }

    pub(crate) fn now(self) -> i64 {
        self.now
    }

    pub(crate) fn day(self, offsets: &[Offset]) -> NaiveDate {
        day_ms(offsets, self.now)
    }

    /// The timer of the day's end, asked as `ask`, whose answer `heard` takes.
    pub(crate) fn ends<H, A, S>(self, offsets: &[Offset], ask: A) -> (Slot<H, A, S>, Sub) {
        prosopon::at(ask, next_day_ms(offsets, self.now))
    }

    /// The answer is the instant the timer fired.
    pub(crate) fn heard(&mut self, answer: Answer) {
        if let Ok(now) = answered::<i64>(answer) {
            self.now = now;
        }
    }
}

/// Noon of the owner's `day`: an instant of that day whatever its offset changes to overnight.
#[must_use]
pub(crate) fn noon(offsets: &[Offset], day: NaiveDate) -> String {
    let noon = day.and_time(NaiveTime::MIN) + Duration::hours(12);
    let minutes = offset_at(offsets, noon.and_utc().timestamp_millis());
    (noon - Duration::minutes(i64::from(minutes)))
        .format("%Y-%m-%dT%H:%M:%S")
        .to_string()
}

/// Its minute today, `yesterday`, or its day; `""` for `""`, and one that does not parse as
/// written (`format.ts`'s `recent`).
#[must_use]
pub(crate) fn recent(offsets: &[Offset], at: &str, today: NaiveDate) -> String {
    if at.is_empty() {
        return String::new();
    }
    match parsed(at) {
        None => at.to_owned(),
        Some(t) => {
            let wall = wall(offsets, t);
            match (today - wall.date()).num_days() {
                0 => wall.format("%H:%M").to_string(),
                1 => "yesterday".to_owned(),
                _ => suzatary_base::day::day_text(wall.date()),
            }
        }
    }
}
