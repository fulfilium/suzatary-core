//! What this device's readings left out (SPEC law 44), by the reader that read it. A reading told
//! again replaces that reader's last, and the page draws the join of every reader's.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use crate::{json, refused};

/// A copy of a chain this device keeps that cannot be used as it is: `Reset` where resetting it
/// from the box is the way out, else a word about the copy, which the wire spells `"None"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Cure {
    #[serde(rename = "None")]
    Word,
    Reset,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    chain: String,
    why: String,
    cure: Cure,
}

/// A name that is no object: its least why, and every object resting on it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Object {
    why: String,
    resting: BTreeSet<String>,
}

/// A semilattice whose bottom is `Left::default()`: names and chains by union, each keeping its
/// least why (and a name every object resting on it), and rows as a set.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Spelled", into = "Spelled")]
pub(crate) struct Left {
    objects: BTreeMap<String, Object>,
    chains: BTreeMap<String, String>,
    rows: BTreeSet<Row>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Spelled {
    objects: Vec<SpelledObject>,
    chains: Vec<SpelledChain>,
    rows: Vec<Row>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SpelledObject {
    name: String,
    why: String,
    resting: BTreeSet<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SpelledChain {
    chain: String,
    why: String,
}

fn least(held: &mut String, why: String) {
    if why < *held {
        *held = why;
    }
}

impl Left {
    fn join(&mut self, other: Left) {
        for (name, o) in other.objects {
            match self.objects.get_mut(&name) {
                Some(held) => {
                    least(&mut held.why, o.why);
                    held.resting.extend(o.resting);
                }
                None => {
                    self.objects.insert(name, o);
                }
            }
        }
        for (chain, why) in other.chains {
            match self.chains.get_mut(&chain) {
                Some(held) => least(held, why),
                None => {
                    self.chains.insert(chain, why);
                }
            }
        }
        self.rows.extend(other.rows);
    }
}

impl From<Spelled> for Left {
    fn from(s: Spelled) -> Left {
        let mut left = Left {
            rows: s.rows.into_iter().collect(),
            ..Left::default()
        };
        for o in s.objects {
            left.join(Left {
                objects: BTreeMap::from([(
                    o.name,
                    Object {
                        why: o.why,
                        resting: o.resting,
                    },
                )]),
                ..Left::default()
            });
        }
        for c in s.chains {
            left.join(Left {
                chains: BTreeMap::from([(c.chain, c.why)]),
                ..Left::default()
            });
        }
        left
    }
}

impl From<Left> for Spelled {
    fn from(left: Left) -> Spelled {
        Spelled {
            objects: left
                .objects
                .into_iter()
                .map(|(name, o)| SpelledObject {
                    name,
                    why: o.why,
                    resting: o.resting,
                })
                .collect(),
            chains: left
                .chains
                .into_iter()
                .map(|(chain, why)| SpelledChain { chain, why })
                .collect(),
            rows: left.rows.into_iter().collect(),
        }
    }
}

/// Each reader's last reading's left-out parts.
#[wasm_bindgen]
#[derive(Default)]
pub struct LeftOut(BTreeMap<String, Left>);

#[wasm_bindgen]
impl LeftOut {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> LeftOut {
        LeftOut::default()
    }

    /// `left` (`{objects, chains, rows}`) as what `reader` last left out; answers the join of
    /// every reader's in the same spelling, each part in name order, or `undefined` when that join
    /// did not move.
    pub fn told(&mut self, reader: &str, left: &str) -> Result<Option<String>, JsError> {
        let left: Left = serde_json::from_str(left)
            .map_err(|e| refused(format!("what {reader} left out: {e}")))?;
        let was = self.all();
        if left == Left::default() {
            self.0.remove(reader);
        } else {
            self.0.insert(reader.to_owned(), left);
        }
        let now = self.all();
        if now == was {
            Ok(None)
        } else {
            json(&now).map(Some)
        }
    }
}

impl LeftOut {
    fn all(&self) -> Left {
        let mut all = Left::default();
        for left in self.0.values() {
            all.join(left.clone());
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use proptest::prelude::*;

    const NAMES: [&str; 4] = ["a1", "b2", "c3", "d4"];
    const WHYS: [&str; 3] = [
        "failed to parse",
        "not held",
        "does not hash to its own name",
    ];

    fn pick(of: &'static [&'static str]) -> impl Strategy<Value = String> {
        prop::sample::select(of).prop_map(str::to_owned)
    }

    fn spelled() -> impl Strategy<Value = Spelled> {
        let object = (
            pick(&NAMES),
            pick(&WHYS),
            prop::collection::btree_set(pick(&NAMES), 0..3),
        )
            .prop_map(|(name, why, resting)| SpelledObject { name, why, resting });
        let chain =
            (pick(&NAMES), pick(&WHYS)).prop_map(|(chain, why)| SpelledChain { chain, why });
        let cure = prop_oneof![Just(Cure::Word), Just(Cure::Reset)];
        let row = (pick(&NAMES), pick(&WHYS), cure).prop_map(|(chain, why, cure)| Row {
            chain,
            why,
            cure,
        });
        (
            prop::collection::vec(object, 0..4),
            prop::collection::vec(chain, 0..3),
            prop::collection::vec(row, 0..3),
        )
            .prop_map(|(objects, chains, rows)| Spelled {
                objects,
                chains,
                rows,
            })
    }

    fn left() -> impl Strategy<Value = Left> {
        spelled().prop_map(Left::from)
    }

    fn joined(a: &Left, b: &Left) -> Left {
        let mut j = a.clone();
        j.join(b.clone());
        j
    }

    proptest! {
        /// Two readers telling in either order, or one telling twice, leave the page one set.
        #[test]
        fn the_join_is_a_semilattice(a in left(), b in left(), c in left()) {
            prop_assert_eq!(joined(&a, &Left::default()), a.clone());
            prop_assert_eq!(joined(&a, &a), a.clone());
            prop_assert_eq!(joined(&a, &b), joined(&b, &a));
            prop_assert_eq!(joined(&joined(&a, &b), &c), joined(&a, &joined(&b, &c)));
        }

        /// Whatever order readers tell in, the register answers the join of each reader's last
        /// telling, and says nothing when that join did not move.
        #[test]
        fn the_register_answers_the_join_of_each_reader_s_last(
            script in prop::collection::vec((0..3usize, spelled()), 0..12),
        ) {
            let mut register = LeftOut::new();
            let mut last: BTreeMap<usize, Left> = BTreeMap::new();
            let mut shown = Left::default();
            for (reader, s) in script {
                let text = serde_json::to_string(&s).expect("a spelling prints");
                let said = register.told(&format!("reader/{reader}"), &text).ok().flatten();
                last.insert(reader, Left::from(s));
                let whole = last.values().fold(Left::default(), |a, b| joined(&a, b));
                prop_assert_eq!(said.is_some(), whole != shown);
                if let Some(said) = said {
                    prop_assert_eq!(serde_json::from_str::<Left>(&said).ok(), Some(whole.clone()));
                }
                shown = whole;
            }
        }
    }
}
