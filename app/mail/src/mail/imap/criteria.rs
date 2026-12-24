//! `UID SEARCH` criteria as data: a conjunction of [`Key`]s, printed by the session that sends
//! them, so no caller writes the protocol's bytes.

use std::fmt;

use chrono::NaiveDate;

/// Spelled out, not taken from a locale: an IMAP server parses English only.
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// `dd-Mon-yyyy`.
fn imap_date(date: NaiveDate) -> String {
    use chrono::Datelike as _;
    let month = MONTHS[(date.month() as usize) - 1];
    format!("{:02}-{month}-{}", date.day(), date.year())
}

/// Every key must match. No key at all is `ALL`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Criteria(Vec<Key>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    /// On the internal date, as every pull's window is.
    Since(NaiveDate),
    Before(NaiveDate),
    From(Quoted),
    To(Quoted),
    Subject(Quoted),
    Body(Quoted),
}

/// Printable ASCII with no `"` and no `\`, so one pair of quotes keeps it one IMAP string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quoted(String);

impl Quoted {
    /// `None` for text an IMAP quoted string cannot carry.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        text.bytes()
            .all(|b| (b' '..=b'~').contains(&b) && b != b'"' && b != b'\\')
            .then(|| Self(text.to_owned()))
    }
}

impl Quoted {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Criteria {
    #[must_use]
    pub fn of(keys: Vec<Key>) -> Self {
        Self(keys)
    }
}

impl fmt::Display for Criteria {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some((first, rest)) = self.0.split_first() else {
            return f.write_str("ALL");
        };
        write!(f, "{first}")?;
        rest.iter().try_for_each(|key| write!(f, " {key}"))
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Key::Since(day) => write!(f, "SINCE {}", imap_date(*day)),
            Key::Before(day) => write!(f, "BEFORE {}", imap_date(*day)),
            Key::From(Quoted(text)) => write!(f, "FROM \"{text}\""),
            Key::To(Quoted(text)) => write!(f, "TO \"{text}\""),
            Key::Subject(Quoted(text)) => write!(f, "SUBJECT \"{text}\""),
            Key::Body(Quoted(text)) => write!(f, "BODY \"{text}\""),
        }
    }
}

impl Criteria {
    /// The keys, in the order they print.
    #[must_use]
    pub fn keys(&self) -> &[Key] {
        &self.0
    }

    /// Read what [`fmt::Display`] prints: `ALL`, or keys with one space between them. A server
    /// reads the text the client sent, so print and parse live together.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        if text == "ALL" {
            return Some(Self::of(Vec::new()));
        }
        let mut keys = Vec::new();
        let mut rest = text;
        loop {
            let (key, after) = Key::read(rest)?;
            keys.push(key);
            if after.is_empty() {
                return Some(Self(keys));
            }
            rest = after.strip_prefix(' ')?;
        }
    }
}

impl Key {
    /// One key from the front of `text`, and what follows it.
    fn read(text: &str) -> Option<(Self, &str)> {
        let (name, rest) = text.split_once(' ')?;
        if let "SINCE" | "BEFORE" = name {
            let (day, after) = rest.split_at(rest.find(' ').unwrap_or(rest.len()));
            let day = NaiveDate::parse_from_str(day, "%d-%b-%Y").ok()?;
            let key = if name == "SINCE" {
                Key::Since(day)
            } else {
                Key::Before(day)
            };
            return Some((key, after));
        }
        let (quoted, after) = rest.strip_prefix('"')?.split_once('"')?;
        let quoted = Quoted::new(quoted)?;
        let key = match name {
            "FROM" => Key::From(quoted),
            "TO" => Key::To(quoted),
            "SUBJECT" => Key::Subject(quoted),
            "BODY" => Key::Body(quoted),
            _ => return None,
        };
        Some((key, after))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).expect("a day")
    }

    fn quoted(text: &str) -> Quoted {
        Quoted::new(text).expect("printable text")
    }

    /// What the client prints is what a server reads back, a quoted text with spaces included.
    #[test]
    fn criteria_print_and_parse_to_each_other() {
        let all = [
            Criteria::of(Vec::new()),
            Criteria::of(vec![Key::Since(day(2026, 8, 28))]),
            Criteria::of(vec![
                Key::Since(day(2023, 1, 1)),
                Key::Before(day(2026, 10, 10)),
                Key::From(quoted("ada")),
                Key::To(quoted("bo cy")),
                Key::Subject(quoted("")),
                Key::Body(quoted("a b")),
            ]),
        ];
        for criteria in all {
            assert_eq!(Criteria::parse(&criteria.to_string()), Some(criteria));
        }
        for refused in [
            "",
            "SINCE",
            "SINCE 1-Foo-2026",
            "FROM ada",
            "FROM \"ada",
            "NEW",
        ] {
            assert_eq!(Criteria::parse(refused), None, "{refused:?}");
        }
    }
}
