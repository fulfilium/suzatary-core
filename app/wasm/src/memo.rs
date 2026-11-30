//! The tab's memoised blocks by the core's rules: a node's content name, the Prodrome's
//! `memo::name`, so a tree named in the tab is named as the core names it; and which kept blocks
//! a device lets go when they pass its budget.

use prodrome_data::event::Hash;
use wasm_bindgen::prelude::*;

/// `memo::name` of the node's own bytes and its children's names in order; a child that is not
/// 64 lowercase hex is refused.
#[wasm_bindgen]
pub fn memo_name(own: &str, children: Vec<String>) -> Result<String, JsError> {
    let children = children
        .into_iter()
        .map(Hash::new)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| crate::refused(e.to_string()))?;
    Ok(prodrome_memo::name(own.as_bytes(), &children)
        .as_str()
        .to_owned())
}

/// A kept block as the device's row spells it, its words aside: its key, what it costs, and when
/// it was last used.
#[derive(Debug, Clone, serde::Deserialize)]
struct Kept {
    key: String,
    bytes: u64,
    used: u64,
}

/// The keys of `kept` to let go so the rest fit `budget` bytes: newest use first, then key, kept
/// until the first that does not fit, and every one after it let go. A function of the set, so
/// two tabs holding the same rows let go the same keys.
fn evicted(mut kept: Vec<Kept>, budget: u64) -> Vec<String> {
    kept.sort_by(|a, b| b.used.cmp(&a.used).then_with(|| a.key.cmp(&b.key)));
    let mut total: u64 = 0;
    let mut spent = false;
    kept.into_iter()
        .filter_map(|k| {
            spent = spent || total.saturating_add(k.bytes) > budget;
            if spent {
                Some(k.key)
            } else {
                total += k.bytes;
                None
            }
        })
        .collect()
}

/// `evicted` over `kept` (`[{key, bytes, used}]`, each a whole number), as JSON `[<key>, …]`.
#[wasm_bindgen]
pub fn blocks_evicted(kept: &str, budget: f64) -> Result<String, JsError> {
    let kept: Vec<Kept> =
        serde_json::from_str(kept).map_err(|e| crate::refused(format!("the kept blocks: {e}")))?;
    crate::json(&evicted(kept, crate::line_rows::whole(budget, "budget")?))
}

#[cfg(test)]
mod tests {
    use super::*;

    use proptest::prelude::*;

    fn kept() -> impl Strategy<Value = Vec<Kept>> {
        proptest::collection::btree_map("[a-e]{1,2}", (1..100u64, 0..50u64), 0..20).prop_map(
            |rows| {
                rows.into_iter()
                    .map(|(key, (bytes, used))| Kept { key, bytes, used })
                    .collect()
            },
        )
    }

    proptest! {
        /// What is kept fits the budget, nothing kept is used less lately than anything let go,
        /// letting go again lets nothing go, and the rows' order of arrival decides nothing.
        #[test]
        fn eviction_keeps_the_newest_that_fit(kept in kept(), budget in 0..800u64, turn in 0usize..20) {
            let gone = evicted(kept.clone(), budget);
            let (left, out): (Vec<&Kept>, Vec<&Kept>) = kept.iter().partition(|k| !gone.contains(&k.key));
            prop_assert!(left.iter().map(|k| k.bytes).sum::<u64>() <= budget);
            for k in &left {
                for g in &out {
                    prop_assert!(k.used >= g.used, "{} kept over {}", k.key, g.key);
                }
            }
            prop_assert!(evicted(left.into_iter().cloned().collect(), budget).is_empty());
            let mut turned = kept.clone();
            turned.rotate_left(turn.min(kept.len()));
            turned.reverse();
            prop_assert_eq!(evicted(turned, budget), gone);
        }
    }

    /// A row as every build since the blocks moved into the device's database keeps it reads
    /// whole, its words beside the fields the order reads.
    #[test]
    fn a_row_as_the_device_keeps_it_is_read() {
        let stored = r#"[{"key":"answer:ab","html":"<p>x</p>","bytes":16,"used":1764000000000}]"#;
        assert_eq!(
            blocks_evicted(stored, 15.0).ok(),
            Some(r#"["answer:ab"]"#.to_owned())
        );
        assert_eq!(blocks_evicted(stored, 16.0).ok(), Some("[]".to_owned()));
    }
}
