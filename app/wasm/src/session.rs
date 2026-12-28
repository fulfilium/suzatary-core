//! What the worker's reading session keeps between two questions: the version of each chain the
//! reading set was last told, and the rows the conversations list last drew with their words,
//! which a list asked again draws with their words while their lines come back.

use std::collections::BTreeMap;

use serde::Deserialize;
use wasm_bindgen::prelude::*;

use crate::{json, parsed};

/// A chain's name and the version of its replica.
#[derive(Deserialize)]
struct Version(String, u32);

/// The version of each chain the reading set last held.
#[derive(Default)]
struct Versions(BTreeMap<String, u32>);

impl Versions {
    fn moved(&self, held: &[Version]) -> Vec<String> {
        held.iter()
            .filter(|Version(name, version)| self.0.get(name) != Some(version))
            .map(|Version(name, _)| name.clone())
            .collect()
    }
}

#[wasm_bindgen]
pub struct Session {
    versions: Versions,
    drawn: Vec<String>,
}

#[wasm_bindgen]
impl Session {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Session {
        Session {
            versions: Versions::default(),
            drawn: Vec::new(),
        }
    }

    /// `held` (`[[chain, version]]`) is every chain held: answers `[chain]`, those whose version is
    /// not the one last kept by [`Session::kept`].
    pub fn moved(&self, held: &str) -> Result<String, JsError> {
        let held: Vec<Version> = parsed("held chains", held)?;
        json(&self.versions.moved(&held))
    }

    /// The reading set holds chain `name` at `version`.
    pub fn kept(&mut self, name: &str, version: u32) {
        self.versions.0.insert(name.to_owned(), version);
    }

    /// The rows the list last drew with their words, `[id]`.
    pub fn drawn(&self) -> Result<String, JsError> {
        json(&self.drawn)
    }

    /// The list was answered drawing `words` (`[id]`) with their words.
    pub fn drew(&mut self, words: &str) -> Result<(), JsError> {
        self.drawn = parsed("words", words)?;
        Ok(())
    }
}

impl Default for Session {
    fn default() -> Self {
        Session::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn held() -> impl Strategy<Value = BTreeMap<String, u32>> {
        let names = ["life", "life-x", "upkeep", "a"].map(str::to_owned);
        prop::collection::btree_map(prop::sample::select(names.to_vec()), 0u32..4, 0..4)
    }

    proptest! {
        /// A chain is said to have moved exactly when its version is not the one last kept.
        #[test]
        fn a_chain_moved_when_its_version_is_not_the_one_kept(kept in held(), now in held()) {
            let given: Vec<Version> = now.iter().map(|(n, v)| Version(n.clone(), *v)).collect();
            let moved = Versions(kept.clone()).moved(&given);
            for (name, version) in &now {
                prop_assert_eq!(moved.contains(name), kept.get(name) != Some(version));
            }
            prop_assert!(moved.iter().all(|name| now.contains_key(name)));
        }
    }
}
