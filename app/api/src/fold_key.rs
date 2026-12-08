//! What names what the box's fold of a chain read: the box's heads of every chain it serves, as
//! the tab last heard them. A fold prices through every chain, so a fold is kept only while none
//! of them has moved. Names no type of this application, so it can join `prodrome-memo`.

use std::collections::{BTreeMap, BTreeSet};

/// A chain's heads as the tab last heard them from the box; the wire spells `Unheard` `null`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(untagged)]
pub enum Heard {
    Heads(BTreeSet<String>),
    Unheard(()),
}

/// `Unheard` while the tab has not heard the box's heads of some chain: such a fold is never
/// kept, since nothing would say when it went stale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FoldKey {
    Read(String),
    Unheard,
}

/// The key of a fold asked when the tab knew `known`: each chain by name, `name:head,head`, `;`
/// between chains.
#[must_use]
pub fn fold_key(known: &BTreeMap<String, Heard>) -> FoldKey {
    let mut each = Vec::with_capacity(known.len());
    for (name, heard) in known {
        match heard {
            Heard::Heads(heads) => {
                each.push(format!(
                    "{name}:{}",
                    heads.iter().cloned().collect::<Vec<_>>().join(",")
                ));
            }
            Heard::Unheard(()) => return FoldKey::Unheard,
        }
    }
    FoldKey::Read(each.join(";"))
}

/// `fold_key` for the page (`web/src/stores/sync.ts`): `known` is `[[chain, heads | null], …]`;
/// answers the key, or `undefined` while a chain is unheard.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "fold_key")]
pub fn fold_key_of(known: &str) -> Result<Option<String>, wasm_bindgen::JsError> {
    let pairs: Vec<(String, Heard)> = serde_json::from_str(known)
        .map_err(|e| wasm_bindgen::JsError::new(&format!("fold_key: {e}")))?;
    Ok(match fold_key(&pairs.into_iter().collect()) {
        FoldKey::Read(key) => Some(key),
        FoldKey::Unheard => None,
    })
}

/// The instant a fold's `next.at` names, in epoch milliseconds: the tab keeps the fold until then.
///
/// # Errors
/// A text that is not an ISO instant, which the box does not send.
pub fn until_ms(at: &str) -> Result<i64, prodrome_data::instant::FplError> {
    prodrome_data::instant::parse_iso(at).map(|t| t.and_utc().timestamp_millis())
}

/// `until_ms` for the page (`web/src/stores/folds.ts`).
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(js_name = "fold_until")]
pub fn fold_until(at: &str) -> Result<f64, wasm_bindgen::JsError> {
    until_ms(at)
        .map(|ms| ms as f64)
        .map_err(|e| wasm_bindgen::JsError::new(&e.to_string()))
}
