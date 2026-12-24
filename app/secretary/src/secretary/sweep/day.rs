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

/// A day as the words name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Named {
    Dated(NaiveDate),
    /// With no year.
    Yearly {
        month: u32,
        day: u32,
    },
}

impl Named {
    /// The day meant by words first written on `written`: with no year, its next occurrence.
    fn from(self, written: NaiveDate) -> Option<NaiveDate> {
        match self {
            Named::Dated(day) => Some(day),
            Named::Yearly { month, day } => (written.year()..=written.year() + YEARS)
                .filter_map(|year| NaiveDate::from_ymd_opt(year, month, day))
                .find(|day| *day >= written),
        }
    }
}

/// The latest day the last of `wordings` names, each given with the day it was written, oldest
/// first. A day with no year counts from the first wording since which the words always named it.
pub(crate) fn last_named(wordings: &[(NaiveDate, String)]) -> Option<NaiveDate> {
    let (_, now) = wordings.last()?;
    days(now)
        .filter_map(|named| {
            let (first, _) = wordings
                .iter()
                .rev()
                .take_while(|(_, words)| days(words).any(|other| other == named))
                .last()?;
            named.from(*first)
        })
        .max()
}

fn days(words: &str) -> impl Iterator<Item = Named> {
    DAY.captures_iter(words).filter_map(|found| named(&found))
}

fn named(found: &Captures<'_>) -> Option<Named> {
    let part = |name| found.name(name).map(|part| part.as_str());
    if let Some(iso) = part("iso") {
        return iso.parse().ok().map(Named::Dated);
    }
    let month = part("end_month")
        .or(part("first_month"))
        .or(part("then_month"))?
        .get(..3)?
        .parse::<chrono::Month>()
        .ok()?
        .number_from_month();
    let day = part("end_day")
        .or(part("first_day"))
        .or(part("then_day"))?
        .parse()
        .ok()?;
    match part("first_year").or(part("then_year")) {
        Some(year) => NaiveDate::from_ymd_opt(year.parse().ok()?, month, day).map(Named::Dated),
        None => Some(Named::Yearly { month, day }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_day_the_words_name() {
        let day = |text: &str| text.parse::<NaiveDate>().expect("a real day");
        for (words, expected) in [
            ("Dinner on 2026-09-04", Some("2026-09-04")),
            ("Dinner on 4 September", Some("2026-09-04")),
            ("Dinner on September 4th", Some("2026-09-04")),
            ("The fair, September 4–6", Some("2026-09-06")),
            ("The fair, August 30 – 2 September", Some("2026-09-02")),
            ("Dinner on 4 September 2025", Some("2025-09-04")),
            ("Dinner on 3 February", Some("2027-02-03")),
            ("Dinner on 9/4", None),
            ("Dinner with Ada", None),
        ] {
            assert_eq!(
                last_named(&[(day("2026-08-20"), words.to_owned())]),
                expected.map(day),
                "{words}"
            );
        }
    }
}
