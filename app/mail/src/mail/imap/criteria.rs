//! `UID SEARCH` criteria as data: a conjunction of [`Key`]s, printed by the session that sends
//! them, so no caller writes the protocol's bytes.

use std::fmt;

use chrono::NaiveDate;

use super::imap_date;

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
    pub fn all() -> Self {
        Self(Vec::new())
    }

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
