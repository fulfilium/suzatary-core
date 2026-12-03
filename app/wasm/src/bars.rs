//! How far each store's sync has come, as the line the page draws for each store that has bytes
//! lacking. The worker tells each store's events; the page draws the lines it is answered.

use serde::{Deserialize, Serialize};
use suzatary_api::wire::StoreName;
use suzatary_store::replica::progress::{Bar, Event, Progress};
use wasm_bindgen::prelude::*;

use crate::{json, refused};

/// What a store's name says in a sentence.
const fn label(store: StoreName) -> &'static str {
    match store {
        StoreName::Inbox => "the inbox",
        StoreName::Lines => "conversations",
        StoreName::Topics => "topics",
        StoreName::TopicAliases => "topic names",
        StoreName::Asks => "refusals",
    }
}

/// Megabytes to one decimal from a tenth of one, else kilobytes.
#[expect(clippy::cast_precision_loss, reason = "a count far below 2^53")]
fn amount(Bar { done, needed }: Bar) -> String {
    let (done, needed) = (done as f64, needed as f64);
    if needed >= 100_000.0 {
        format!("{:.1} of {:.1} MB", done / 1e6, needed / 1e6)
    } else {
        format!(
            "{} of {} KB",
            (done / 1e3).round(),
            (needed / 1e3).round().max(1.0)
        )
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Told {
    name: StoreName,
    event: Event,
}

#[derive(Serialize, PartialEq)]
struct Line {
    said: String,
    done: u64,
    needed: u64,
}

/// Each store's sync.
#[wasm_bindgen]
#[derive(Default)]
pub struct Bars(Progress<StoreName>);

#[wasm_bindgen]
impl Bars {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Bars {
        Bars::default()
    }

    /// `told` (`{name, event}`, the event as `suzatary_store::replica::progress::Event` spells it)
    /// moves the store's sync; answers the lines to draw, one per store with bytes lacking, in the
    /// stores' order (`[{said, done, needed}]`), or `undefined` when they did not move.
    pub fn told(&mut self, told: &str) -> Result<Option<String>, JsError> {
        let Told { name, event } =
            serde_json::from_str(told).map_err(|e| refused(format!("a sync's event: {e}")))?;
        let was = self.lines();
        self.0.step(name, event);
        let now = self.lines();
        if now == was {
            Ok(None)
        } else {
            json(&now).map(Some)
        }
    }
}

impl Bars {
    fn lines(&self) -> Vec<Line> {
        self.0
            .bars()
            .into_iter()
            .map(|(store, bar)| Line {
                said: format!("Syncing {} · {}", label(store), amount(bar)),
                done: bar.done,
                needed: bar.needed,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(told: &[&str]) -> String {
        let mut bars = Bars::new();
        let mut last = String::new();
        for t in told {
            if let Ok(Some(now)) = bars.told(t) {
                last = now;
            }
        }
        last
    }

    #[test]
    fn a_sync_is_said_in_megabytes_from_a_tenth_of_one_and_kilobytes_below() {
        let said = lines(&[
            r#"{"name":"lines","event":{"type":"Asked","bytes":1100000}}"#,
            r#"{"name":"lines","event":{"type":"Came","bytes":400000}}"#,
            r#"{"name":"inbox","event":{"type":"Piece","size":40000,"weight":2000}}"#,
        ]);
        assert_eq!(
            said,
            r#"[{"said":"Syncing the inbox · 2 of 40 KB","done":2000,"needed":40000},{"said":"Syncing conversations · 0.4 of 1.1 MB","done":400000,"needed":1100000}]"#
        );
    }
}
