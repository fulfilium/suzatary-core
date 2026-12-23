//! The days a todo's own words name, read from its text and from nothing else.

use std::sync::LazyLock;

use chrono::{Datelike as _, NaiveDate};
use regex::{Captures, Regex};

/// The years searched for a day written with no year: 29 February can be eight years away.
const YEARS: i32 = 8;

/// A day as a person writes one: `2026-09-04`, `4 September 2026`, `September 4–6`. One
/// alternation, so no two days share a character. A numeric form (`9/4`) is no day here, because
/// its order is a guess.
static DAY: LazyLock<Regex> = LazyLock::new(|| {
    let month = "(?:Jan(?:uary)?|Feb(?:ruary)?|Mar(?:ch)?|Apr(?:il)?|May|June?|July?|Aug(?:ust)?\
                 |Sept?(?:ember)?|Oct(?:ober)?|Nov(?:ember)?|Dec(?:ember)?)";
    let day = "[0-9]{1,2}";
    let th = "(?:st|nd|rd|th)?";
    let year = r"(?:\.?,?\s+(?P<YEAR>20[0-9]{2})\b)?";
    let first = year.replace("YEAR", "first_year");
    let then = year.replace("YEAR", "then_year");
    Regex::new(&format!(
        r"\b(?P<iso>20[0-9]{{2}}-[0-9]{{2}}-[0-9]{{2}})(?:T|\b)|\b(?P<first_day>{day}){th}\s+(?:of\s+)?(?P<first_month>{month})\b{first}|\b(?P<then_month>{month})\.?\s+(?P<then_day>{day}){th}\b(?:\s*[-–—]\s*(?P<end_day>{day}){th}\b(?:\s+(?P<end_month>{month})\b)?)?{then}"
    ))
    .expect("a fixed pattern")
});

/// The latest day `text` names. A day with no year is its first occurrence on or after
/// `created`, the day the text was written.
pub(crate) fn last_named(text: &str, created: NaiveDate) -> Option<NaiveDate> {
    DAY.captures_iter(text)
        .filter_map(|found| named(&found, created))
        .max()
}

fn named(found: &Captures<'_>, created: NaiveDate) -> Option<NaiveDate> {
    let part = |name| found.name(name).map(|part| part.as_str());
    if let Some(iso) = part("iso") {
        return iso.parse().ok();
    }
    let month = part("end_month")
        .or(part("first_month"))
        .or(part("then_month"))?
        .get(..3)?
        .parse::<chrono::Month>()
        .ok()?
        .number_from_month();
    let day: u32 = part("end_day")
        .or(part("first_day"))
        .or(part("then_day"))?
        .parse()
        .ok()?;
    match part("first_year").or(part("then_year")) {
        Some(year) => NaiveDate::from_ymd_opt(year.parse().ok()?, month, day),
        None => (created.year()..=created.year() + YEARS)
            .filter_map(|year| NaiveDate::from_ymd_opt(year, month, day))
            .find(|day| *day >= created),
    }
}
