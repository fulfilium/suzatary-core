//! What the mechanical mail verbs answer: part of the versioned MCP surface, so field order is
//! declaration order, absence has one spelling, and `timestamp` is always [`shown_timestamp`]'s.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// One queue or search row: `hash` is what `mark` takes and `id` what `show` takes; they are not
/// interchangeable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    /// The canonical content hash, the dedup identity.
    pub hash: String,
    /// The notmuch locator.
    pub id: String,
    /// Lower-cased.
    pub sender: String,
    /// The Subject, RFC 2047 decoded.
    pub title: String,
    /// `null` when the `Date:` header would not parse; see [`shown_timestamp`].
    pub timestamp: Option<String>,
    pub container: String,
    /// One message on three accounts is one row with `sources: 3`.
    pub sources: usize,
    /// The kinds of held value it names, never a value or its digits.
    pub held: suzatary_held::held_value::Kinds,
}

/// The label is what tells "Modify reservation" apart from forty tracking-wrapped lookalikes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Link {
    pub url: String,
    /// The text it stood behind, `""` for a bare URL.
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Message {
    /// The notmuch locator.
    pub id: String,
    pub tags: Vec<String>,
    /// Every header, not the page's whitelist: an agent judging a message wants `List-Id`.
    pub headers: std::collections::BTreeMap<String, String>,
    /// HTML converted, never truncated (the cap is the page's).
    pub body: String,
    pub links: Vec<Link>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Show {
    Shown(Message),
    /// No message by that locator or hash is stored, which is an answer, not a failure.
    NotFound {
        /// What was asked for.
        id: String,
    },
    Ambiguous(suzatary_mail::mail::hash_prefix::Ambiguous),
}

/// `{error, id, matches}` names the colliding hashes so the agent can correct itself.
#[derive(Serialize)]
#[serde(untagged)]
enum Printed<'a> {
    Shown(&'a Message),
    NotFound {
        gone: &'static str,
        id: &'a str,
    },
    Ambiguous {
        error: String,
        id: &'a str,
        matches: &'a [String],
    },
}

impl Serialize for Show {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Show::Shown(message) => Printed::Shown(message),
            Show::NotFound { id } => Printed::NotFound {
                gone: super::gone::SAID,
                id,
            },
            Show::Ambiguous(ambiguous) => Printed::Ambiguous {
                error: ambiguous.to_string(),
                id: &ambiguous.prefix,
                matches: &ambiguous.matches,
            },
        }
        .serialize(serializer)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Marked {
    /// Exactly as passed in: a prefix stays a prefix.
    pub marked: String,
    pub disposition: super::state::Disposition,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NoiseAdded {
    /// As stored (lower-cased), not as typed.
    pub noise_added: String,
}

/// An instant as a model reads it, `YYYY-MM-DD HH:MM:SS+00:00` (a space, not a `T`): in UTC, and
/// saying so.
#[must_use]
pub fn shown_timestamp(at: DateTime<Utc>) -> String {
    at.format("%Y-%m-%d %H:%M:%S+00:00").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timestamp_says_its_zone() {
        let at = DateTime::from_timestamp(1_678_146_420, 0).expect("an instant");
        assert_eq!(shown_timestamp(at), "2023-03-06 23:47:00+00:00");
    }
}
