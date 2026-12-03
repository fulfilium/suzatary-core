//! A row of the device that is a set of texts, `{literals: [...]}`, which only grows by union: the
//! told set (`own/seen`) and the refusals acted on (`own/acted`).

use std::collections::BTreeSet;

use wasm_bindgen::prelude::*;

use crate::{json, refused};

/// Spelled with no repeats, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Literals {
    literals: BTreeSet<String>,
}

impl Literals {
    fn join(&mut self, other: Literals) {
        self.literals.extend(other.literals);
    }

    pub(crate) fn retain(&mut self, keep: impl FnMut(&String) -> bool) {
        self.literals.retain(keep);
    }
}

/// The set rows `a` and `b` (each `{literals}`) joined, in the same spelling; refused where either
/// does not read.
#[wasm_bindgen]
pub fn own_set_join(a: &str, b: &str) -> Result<String, JsError> {
    let row = |text: &str| {
        serde_json::from_str::<Literals>(text)
            .map_err(|e| refused(format!("a set row of the device: {e}")))
    };
    let mut joined = row(a)?;
    joined.join(row(b)?);
    json(&joined)
}

#[cfg(test)]
mod tests {
    use super::*;

    use proptest::prelude::*;

    /// Texts that repeat across rows, with the characters a print holds; none is above U+FFFF, where
    /// JavaScript's sort by UTF-16 units and Rust's by code points differ.
    fn literals() -> impl Strategy<Value = Vec<String>> {
        let text = prop::collection::vec(
            prop_oneof![
                Just("a"),
                Just("B"),
                Just("…"),
                Just("é"),
                Just("\u{0}waits")
            ],
            0..3,
        )
        .prop_map(|parts| parts.concat());
        prop::collection::vec(text, 0..6)
    }

    fn spelled(literals: &[String]) -> String {
        serde_json::json!({ "literals": literals }).to_string()
    }

    fn joined(a: &str, b: &str) -> String {
        own_set_join(a, b).expect("both rows read")
    }

    proptest! {
        /// Two tabs that keep the same texts in any order, or keep one twice, hold the same row.
        #[test]
        fn the_join_is_commutative_associative_and_idempotent(
            a in literals(),
            b in literals(),
            c in literals(),
        ) {
            let (a, b, c) = (joined(&spelled(&a), "{\"literals\":[]}"), spelled(&b), spelled(&c));
            prop_assert_eq!(joined(&a, &b), joined(&b, &a));
            prop_assert_eq!(joined(&joined(&a, &b), &c), joined(&a, &joined(&b, &c)));
            prop_assert_eq!(joined(&a, &a), a);
        }

        /// The join prints what the tab's join printed before the core did:
        /// `{literals: [...new Set([...a.literals, ...b.literals])].sort()}`.
        #[test]
        fn the_join_prints_as_the_tab_did(a in literals(), b in literals()) {
            let mut reference: Vec<String> = a.iter().chain(&b).cloned().collect();
            reference.sort_by(|x, y| x.encode_utf16().cmp(y.encode_utf16()));
            reference.dedup();
            prop_assert_eq!(joined(&spelled(&a), &spelled(&b)), spelled(&reference));
        }
    }
}
