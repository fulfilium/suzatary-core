//! What a tape asks of a lookup: the query, how many fetches it makes, and what it answers.

use serde::Deserialize;

use crate::Hit;
use crate::tape::{TapeError, plain};

/// The `[lookup]` table of a tape, parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Looking {
    query: String,
    fetches: usize,
    outcome: Expected,
}

/// What the lookup must answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Expected {
    /// Exactly these hits, in this order.
    Items(Vec<Hit>),
    /// It fails, and its words say this.
    Refuses(String),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawLookup {
    query: String,
    #[serde(default)]
    fetches: usize,
    refuses: Option<String>,
    #[serde(default)]
    items: Vec<RawHit>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawHit {
    title: String,
    url: String,
    snippet: String,
}

impl RawLookup {
    /// The table as a tape's grammar holds it.
    ///
    /// # Errors
    /// A binary query or hit, or a table that both gives items and refuses.
    pub(crate) fn parse(self) -> Result<Looking, TapeError> {
        let items: Vec<Hit> = self
            .items
            .into_iter()
            .map(|hit| Hit {
                title: hit.title,
                url: hit.url,
                snippet: hit.snippet,
            })
            .collect();
        let text = |hit: &Hit| plain(&hit.title) && plain(&hit.url) && plain(&hit.snippet);
        if !plain(&self.query) || !items.iter().all(text) {
            return Err(TapeError::LookupBinary);
        }
        let outcome = match (self.refuses, items.is_empty()) {
            (Some(words), true) => Expected::Refuses(words),
            (Some(_), false) => return Err(TapeError::LookupOutcome),
            (None, _) => Expected::Items(items),
        };
        Ok(Looking {
            query: self.query,
            fetches: self.fetches,
            outcome,
        })
    }
}

impl Looking {
    /// The question the tape puts to the lookup.
    #[must_use]
    pub(crate) fn query(&self) -> &str {
        &self.query
    }

    /// How many fetches the lookup must make.
    #[must_use]
    pub(crate) const fn fetches(&self) -> usize {
        self.fetches
    }

    #[must_use]
    pub(crate) const fn outcome(&self) -> &Expected {
        &self.outcome
    }
}
