//! The device's told set, the `own/seen` row: a key per refusal or wait the person was told of.

use wasm_bindgen::prelude::*;

/// A key of the told set. A stored format: a refusal is spelled as its print, and a wait as its
/// print and `\0waits`, so being told a write waits never keeps its refusal unsaid.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(from = "String", into = "String")]
pub(crate) enum Told {
    Refused(String),
    Waits(String),
}

const WAITS: &str = "\u{0}waits";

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
