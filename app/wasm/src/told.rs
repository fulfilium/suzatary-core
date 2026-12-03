//! The device's told set, the `own/seen` row: a key per refusal or wait the person was told of.

use wasm_bindgen::prelude::*;

use crate::literals::Literals;
use crate::own_row::Row;
use crate::{json, refused};

/// A key of the told set. A stored format: a refusal is spelled as its print, and a wait as its
/// print and `\0waits`, so being told a write waits never keeps its refusal unsaid.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(from = "String", into = "String")]
pub(crate) enum Told {
    Refused(String),
    Waits(String),
}

const WAITS: &str = "\u{0}waits";

impl Told {
    pub(crate) fn print(&self) -> &str {
        match self {
            Told::Refused(print) | Told::Waits(print) => print,
        }
    }
}

impl From<String> for Told {
    fn from(key: String) -> Self {
        match key.strip_suffix(WAITS) {
            Some(print) => Told::Waits(print.to_owned()),
            None => Told::Refused(key),
        }
    }
}

impl From<Told> for String {
    fn from(told: Told) -> Self {
        match told {
            Told::Refused(print) => print,
            Told::Waits(print) => format!("{print}{WAITS}"),
        }
    }
}

/// The told set's key of a wait for `print`.
#[wasm_bindgen]
#[must_use]
pub fn told_waits(print: &str) -> String {
    Told::Waits(print.to_owned()).into()
}

/// The `own/seen` row `seen` (`{literals}`) trimmed to the keys whose print is a record the
/// `own/lines` row `lines` keeps, in the same spelling; refused where either does not read.
#[wasm_bindgen]
pub fn own_seen_trim(seen: &str, lines: &str) -> Result<String, JsError> {
    let mut seen: Literals =
        serde_json::from_str(seen).map_err(|e| refused(format!("the told set: {e}")))?;
    let lines = Row::read(lines)?;
    seen.retain(|key| lines.holds(Told::from(key.to_owned()).print()));
    json(&seen)
}

#[cfg(test)]
mod tests {
    use super::*;

    use proptest::prelude::*;
    use serde_json::json;

    fn print() -> impl Strategy<Value = String> {
        (0..4u8).prop_map(|n| format!("Change(… {n} “é”)"))
    }

    fn key() -> impl Strategy<Value = String> {
        (print(), any::<bool>()).prop_map(|(print, waits)| {
            if waits {
                format!("{print}\u{0}waits")
            } else {
                print
            }
        })
    }

    proptest! {
        /// As the tab trimmed: `literals.filter(l => left.has(l.split(WAITS)[0]))`.
        #[test]
        fn the_trim_keeps_the_keys_of_kept_records(
            keys in prop::collection::vec(key(), 0..8),
            kept in prop::collection::vec(print(), 0..4),
        ) {
            let seen = json!({ "literals": keys }).to_string();
            let records: Vec<_> = kept
                .iter()
                .map(|l| json!({ "literal": l, "keys": {}, "answer": "Unsent" }))
                .collect();
            let lines = json!({ "records": records }).to_string();
            let mut reference: Vec<String> = keys
                .into_iter()
                .filter(|k| kept.iter().any(|l| Some(l.as_str()) == k.split("\u{0}waits").next()))
                .collect();
            reference.sort();
            reference.dedup();
            prop_assert_eq!(
                own_seen_trim(&seen, &lines).ok(),
                Some(json!({ "literals": reference }).to_string())
            );
        }
    }
}
