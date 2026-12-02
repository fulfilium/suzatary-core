//! The laws a source is held to beyond its schema's, checked over runs of the host's own code: from
//! no cursor twice and from its own cursor once, all at one instant over one tape.

use std::fmt;

use suzatary_services::plugin::admit;

use crate::{Effects, Run, Source, Synced};

/// One law of a trial, in the order they are checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Law {
    /// The run answers, and every request it makes is answered.
    Replays,
    /// Every item parses into the schema, prints back the same, and says the plugin wrote it.
    Items,
    /// A second run from no cursor gives the same items, cursor and requests.
    Deterministic,
    /// A run from its own cursor answers and emits no item the first run did not, so learning
    /// it after the first learns nothing.
    Idempotent,
}

impl Law {
    /// Every law, in the order a trial checks them.
    pub const ALL: [Law; 4] = [
        Law::Replays,
        Law::Items,
        Law::Deterministic,
        Law::Idempotent,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Law::Replays => "replays",
            Law::Items => "items",
            Law::Deterministic => "deterministic",
            Law::Idempotent => "idempotent",
        }
    }
}

impl fmt::Display for Law {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The first law a trial broke, and why, in the host's words.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("it breaks the law `{law}`: {why}")]
pub struct Broken {
    pub law: Law,
    pub why: String,
}

/// Three runs of one source with one set of effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trial {
    first: Run,
    again: Run,
    onward: Run,
}

impl Trial {
    /// Run `source` from no cursor twice, then from the first run's cursor.
    #[must_use]
    pub fn of(source: &Source, effects: &Effects) -> Self {
        let first = source.sync(effects, None);
        let again = source.sync(effects, None);
        let cursor = first
            .result
            .as_ref()
            .ok()
            .map(|synced| synced.cursor.clone());
        let onward = source.sync(effects, cursor.as_deref());
        Self {
            first,
            again,
            onward,
        }
    }

    /// Hold the trial to every [`Law`] in order: the first run's items, or the first law broken.
    ///
    /// # Errors
    /// The first [`Broken`] law.
    pub fn laws(&self, source: &Source) -> Result<&Synced, Broken> {
        let broken = |law, why: String| Broken { law, why };
        let first = answered(&self.first).map_err(|why| broken(Law::Replays, why))?;
        for (place, item) in first.items.iter().enumerate() {
            admit(source.schema(), source.manifest().name(), item)
                .map_err(|refused| broken(Law::Items, format!("item {}: {refused}", place + 1)))?;
        }
        if (&self.again.result, &self.again.fetches) != (&self.first.result, &self.first.fetches) {
            return Err(broken(
                Law::Deterministic,
                "a second run from no cursor gave other items, another cursor or other requests"
                    .to_owned(),
            ));
        }
        let onward = answered(&self.onward)
            .map_err(|why| broken(Law::Idempotent, format!("from its own cursor, {why}")))?;
        if let Some(place) = onward
            .items
            .iter()
            .position(|item| !first.items.contains(item))
        {
            return Err(broken(
                Law::Idempotent,
                format!(
                    "from its own cursor, item {} is one the first run did not emit",
                    place + 1
                ),
            ));
        }
        Ok(first)
    }
}

/// What `run` answered, when it answered and every request it made was answered.
fn answered(run: &Run) -> Result<&Synced, String> {
    let synced = run
        .result
        .as_ref()
        .map_err(|failed| format!("the run failed: {failed}"))?;
    match run
        .fetches
        .iter()
        .find_map(|fetch| fetch.outcome.as_ref().err())
    {
        Some(refused) => Err(format!(
            "a request was refused ({refused}); in a trial every request is answered from the tape"
        )),
        None => Ok(synced),
    }
}
