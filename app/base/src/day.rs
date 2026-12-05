//! A day and an instant as text: `2026-10-07` and `2026-10-07 09:00`.

use chrono::{NaiveDate, NaiveDateTime};
use thiserror::Error;

const DAY: &str = "%Y-%m-%d";
const MINUTE: &str = "%Y-%m-%d %H:%M";

/// A text that is not a day. It reads after the name of what was asked for: `since must be
/// YYYY-MM-DD, got 'soon'`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("must be YYYY-MM-DD, got {got}")]
pub struct NotADay {
    got: String,
}

/// The day `text` names, written `YYYY-MM-DD`.
pub fn parse_day(text: &str) -> Result<NaiveDate, NotADay> {
    NaiveDate::parse_from_str(text, DAY).map_err(|_| NotADay {
        got: crate::refusal::shown(text),
    })
}

/// `day` as `parse_day` reads it.
#[must_use]
pub fn day_text(day: NaiveDate) -> String {
    day.format(DAY).to_string()
}

/// `at` to the minute, as a card says it: `2026-10-07 09:00`.
#[must_use]
pub fn instant_text(at: NaiveDateTime) -> String {
    at.format(MINUTE).to_string()
}
