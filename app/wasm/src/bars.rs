//! How far each sync has come, as the lines the page draws: one for each store with bytes under
//! way, one for each chain whose first fetch is under way, and one for each chain that waits.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use suzatary_api::wire::StoreName;
use suzatary_base::chains;
use ts_rs::TS;
use wasm_bindgen::prelude::*;

use crate::progress::{Bar, IDLE, One, Progress, SyncEvent};
use crate::{json, parsed};

/// What a store's name says in a sentence.
pub(crate) const fn label(store: StoreName) -> &'static str {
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

/// What happened to a store's or a chain's sync.
#[derive(Deserialize, TS)]
#[serde(tag = "of", deny_unknown_fields)]
pub(crate) enum SyncTold {
    Store {
        name: StoreName,
        event: SyncEvent,
    },
    Chain {
        name: String,
        event: SyncEvent,
    },
    /// What the landed chain lacks once a fetch of it has ended, whole or not.
    Lacks {
        chain: String,
        #[ts(type = "number")]
        objects: u64,
    },
    /// The chain is started over, by a reset or a new epoch.
    Anew {
        chain: String,
    },
}

/// How far a chain has come on this device.
#[derive(Clone, Copy)]
enum Chain {
    /// Never held whole, with what is under way of its first fetch.
    First(One),
    /// Never held whole, and a fetch ended short: it waits until bytes come.
    Stalled(One),
    /// Held whole, so what comes after is not said.
    Whole,
    /// Held whole once, and a fetch ended short.
    Behind,
}

impl Chain {
    fn fetched(self, event: SyncEvent) -> Chain {
        match self {
            Chain::First(one) => Chain::First(one.step(event)),
            Chain::Stalled(one) => {
                let one = one.step(event);
                if matches!(event, SyncEvent::Came { .. }) && one.bar().is_some() {
                    Chain::First(one)
                } else {
                    Chain::Stalled(one)
                }
            }
            Chain::Whole | Chain::Behind => self,
        }
    }

    fn ended(self, lacking: u64) -> Chain {
        match (self, lacking) {
            (_, 0) => Chain::Whole,
            (Chain::First(one) | Chain::Stalled(one), _) => Chain::Stalled(one),
            (Chain::Whole | Chain::Behind, _) => Chain::Behind,
        }
    }
}

/// A sync as the page draws it: bytes under way and their sentence, or what a chain waits for.
#[derive(Serialize, PartialEq, TS)]
#[serde(tag = "type")]
pub(crate) enum BarLine {
    Syncing {
        /// The store's name in a sentence.
        of: String,
        said: String,
        #[ts(type = "number")]
        done: u64,
        #[ts(type = "number")]
        needed: u64,
    },
    Waiting {
        of: String,
        said: String,
    },
}

/// Each sync.
#[wasm_bindgen]
#[derive(Default)]
pub struct Bars(Syncs);

#[derive(Default)]
struct Syncs {
    stores: Progress<StoreName>,
    /// A chain never told has asked for nothing.
    chains: BTreeMap<String, Chain>,
}

impl Syncs {
    fn chain(&mut self, name: String) -> &mut Chain {
        self.chains.entry(name).or_insert(Chain::First(IDLE))
    }
}

#[wasm_bindgen]
impl Bars {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Bars {
        Bars::default()
    }

    /// Moves a sync as `told`, a `SyncTold`, says; answers the `BarLine`s to draw, the syncing before
    /// the waiting, or `undefined` when they did not move.
    pub fn told(&mut self, told: &str) -> Result<Option<String>, JsError> {
        let told = parsed("a sync's event", told)?;
        let was = self.lines();
        match told {
            SyncTold::Store { name, event } => self.0.stores.step(name, event),
            SyncTold::Chain { name, event } => {
                let chain = self.0.chain(name);
                *chain = chain.fetched(event);
            }
            SyncTold::Lacks { chain, objects } => {
                let chain = self.0.chain(chain);
                *chain = chain.ended(objects);
            }
            SyncTold::Anew { chain } => {
                self.0.chains.remove(&chain);
            }
        }
        let now = self.lines();
        if now == was {
            Ok(None)
        } else {
            json(&now).map(Some)
        }
    }
}

impl Bars {
    fn lines(&self) -> Vec<BarLine> {
        let mut syncing: Vec<(&str, Bar)> = self
            .0
            .stores
            .bars()
            .into_iter()
            .map(|(name, bar)| (label(name), bar))
            .collect();
        let mut waiting = Vec::new();
        for (name, chain) in &self.0.chains {
            let list = chains::spoken(name);
            match chain {
                Chain::First(one) => syncing.extend(one.bar().map(|bar| (list, bar))),
                Chain::Stalled(_) | Chain::Behind => waiting.push(BarLine::Waiting {
                    of: list.to_owned(),
                    said: format!("Part of {list} is not on this device yet"),
                }),
                Chain::Whole => {}
            }
        }
        syncing
            .into_iter()
            .map(|(what, bar)| BarLine::Syncing {
                of: what.to_owned(),
                said: format!("Syncing {what} · {}", amount(bar)),
                done: bar.done,
                needed: bar.needed,
            })
            .chain(waiting)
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
            r#"{"of":"Store","name":"lines","event":{"type":"Asked","bytes":1100000}}"#,
            r#"{"of":"Store","name":"lines","event":{"type":"Came","bytes":400000}}"#,
            r#"{"of":"Store","name":"inbox","event":{"type":"Piece","size":40000,"weight":2000}}"#,
        ]);
        assert_eq!(
            said,
            r#"[{"type":"Syncing","of":"the inbox","said":"Syncing the inbox · 2 of 40 KB","done":2000,"needed":40000},{"type":"Syncing","of":"conversations","said":"Syncing conversations · 0.4 of 1.1 MB","done":400000,"needed":1100000}]"#
        );
    }

    #[test]
    fn a_chain_says_its_bytes_only_until_it_was_first_whole() {
        const LOST: &str = r#"{"of":"Chain","name":"life","event":{"type":"Lost","bytes":2000}}"#;
        const ASKED: &str = r#"{"of":"Chain","name":"life","event":{"type":"Asked","bytes":2000}}"#;
        const HALF: &str = r#"{"of":"Chain","name":"life","event":{"type":"Came","bytes":1000}}"#;
        const SHORT: &str = r#"{"of":"Lacks","chain":"life","objects":1}"#;
        const WHOLE: &str = r#"{"of":"Lacks","chain":"life","objects":0}"#;
        const NONE: &str = "[]";
        const WAITS: &str = r#"[{"type":"Waiting","of":"My todos","said":"Part of My todos is not on this device yet"}]"#;
        let syncing = |done: u64| {
            format!(
                r#"[{{"type":"Syncing","of":"My todos","said":"Syncing My todos · {} of 2 KB","done":{done},"needed":2000}}]"#,
                done / 1000
            )
        };
        let (none_came, half_came) = (syncing(0), syncing(1000));
        let steps = [
            // The first fetch is lost, asked again, and comes.
            (ASKED, none_came.as_str()),
            (LOST, NONE),
            (SHORT, WAITS),
            (ASKED, WAITS),
            (HALF, half_came.as_str()),
            (HALF, NONE),
            (WHOLE, NONE),
            // A small change comes.
            (ASKED, NONE),
            (HALF, NONE),
            (HALF, NONE),
            (WHOLE, NONE),
            // A small change is lost, asked again, and comes.
            (ASKED, NONE),
            (LOST, NONE),
            (SHORT, WAITS),
            (ASKED, WAITS),
            (HALF, WAITS),
            (HALF, WAITS),
            (WHOLE, NONE),
        ];
        let mut bars = Bars::new();
        for (at, (told, shown)) in steps.into_iter().enumerate() {
            assert!(bars.told(told).is_ok(), "step {at}");
            let now = serde_json::to_string(&bars.lines()).unwrap_or_default();
            assert_eq!(now, shown, "step {at}");
        }
    }
}
