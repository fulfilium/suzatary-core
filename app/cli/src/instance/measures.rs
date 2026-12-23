//! `[[measures]]`: a situation of a store whose level the daily measuring job writes.

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};
use suzatary_base::chains::ChainName;
use suzatary_plan::measured::{ACTOR, Source};

/// One `[[measures]]` entry.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Measure {
    pub store: ChainName,
    pub situation: String,
    pub window_days: NonZeroU32,
    #[serde(flatten)]
    pub source: Source,
}

impl Measure {
    /// The entry checked against the chains the instance serves.
    pub(crate) fn checked(self, serves: impl Fn(&ChainName) -> bool) -> Result<Measure, String> {
        if !serves(&self.store) {
            return Err(format!(
                "[[measures]] {}/{}: {:?} is not a chain this instance serves",
                self.store.as_str(),
                self.situation,
                self.store.as_str()
            ));
        }
        Ok(self)
    }
}

impl super::file::File {
    /// Puts [`ACTOR`] on the roster of each chain a `[[measures]]` entry names, so a store's
    /// roster, and the writers of a public store's door 1 read from it, need not list it.
    ///
    /// # Errors
    /// A chain that names it untrusted.
    pub(crate) fn rostering_the_measure(&mut self) -> anyhow::Result<()> {
        let actor = prodrome_data::event::Actor::new(ACTOR).map_err(|e| anyhow::anyhow!("{e}"))?;
        for chain in &mut self.chains {
            if !self.measures.iter().any(|entry| entry.store == chain.name) {
                continue;
            }
            anyhow::ensure!(
                !chain.untrusted.contains(&actor),
                "chain {:?} calls {:?} untrusted, and its levels are measured",
                chain.name.as_str(),
                ACTOR
            );
            if !chain.actors.contains(&actor) {
                chain.actors.push(actor.clone());
            }
        }
        Ok(())
    }
}
