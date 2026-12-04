//! What the worker's reading session keeps between two questions: the version of each chain the
//! reading set was last told, and the rows the conversations list last drew with their words,
//! which a list asked again draws with their words while their lines come back.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use crate::{json, refused};

/// A chain's name and the version of its replica.
#[derive(Deserialize)]
struct Version(String, u32);

/// The version of each chain the reading set last held.
#[derive(Default)]
struct Versions(BTreeMap<String, u32>);

impl Versions {
    fn moved(&self, held: &[Version]) -> Moved {
        let changed = held
            .iter()
            .filter(|Version(name, version)| self.0.get(name) != Some(version))
            .map(|Version(name, _)| name.clone())
            .collect();
        let mut set: Vec<String> = held
            .iter()
            .map(|Version(name, version)| format!("{name}:{version}"))
            .collect();
        set.sort();
        Moved {
            set: set.join(";"),
            changed,
        }
    }
}

/// The reading set's name, and the chains whose version moved since it was last named.
#[derive(Serialize)]
struct Moved {
    set: String,
    changed: Vec<String>,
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

    /// `held` (`[[chain, version]]`) is every chain held: answers `{set, changed}`, the name of
    /// the set (each chain with its version, sorted) and the chains whose version is not the one
    /// last kept by [`Session::kept`].
    pub fn moved(&self, held: &str) -> Result<String, JsError> {
        let held: Vec<Version> =
            serde_json::from_str(held).map_err(|e| refused(format!("held chains: {e}")))?;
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
        self.drawn = serde_json::from_str(words).map_err(|e| refused(format!("words: {e}")))?;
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
    use std::collections::HashMap;

    /// The worker's rule before this one: a map of versions in a closure, told chain by chain.
    fn old(held: &[(String, u32)], in_set: &mut HashMap<String, u32>) -> (String, Vec<String>) {
        let mut changed = Vec::new();
        for (name, version) in held {
            if in_set.get(name) == Some(version) {
                continue;
            }
            changed.push(name.clone());
            in_set.insert(name.clone(), *version);
        }
        let mut set: Vec<String> = held.iter().map(|(n, v)| format!("{n}:{v}")).collect();
        set.sort();
        (set.join(";"), changed)
    }

    fn held() -> impl Strategy<Value = Vec<Vec<(String, u32)>>> {
        let names = ["life", "life-x", "upkeep", "a"];
        let one = prop::collection::btree_map(prop::sample::select(names.to_vec()), 0u32..4, 0..4)
            .prop_map(|m| m.into_iter().map(|(n, v)| (n.to_owned(), v)).collect());
        prop::collection::vec(one, 1..12)
    }

    proptest! {
        /// Over any run of held chains, each told and then kept, the set's name and the chains
        /// said to have moved are the closure's.
        #[test]
        fn agrees_with_the_closure_it_replaced(run in held()) {
            let mut was = HashMap::new();
            let mut versions = Versions::default();
            for held in run {
                let Moved { set, changed } = versions.moved(
                    &held.iter().map(|(n, v)| Version(n.clone(), *v)).collect::<Vec<_>>(),
                );
                prop_assert_eq!((set, changed), old(&held, &mut was));
                for (name, version) in &held {
                    versions.0.insert(name.clone(), *version);
                }
            }
        }
    }
}
