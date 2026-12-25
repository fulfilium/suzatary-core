//! How far each sync has come, as the lines the page draws: one for each store or chain with
//! bytes under way, and one for each chain that still waits for objects with nothing under way.
//! The worker tells what happened; the page draws the lines it is answered.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use suzatary_api::wire::StoreName;
use wasm_bindgen::prelude::*;

use crate::progress::{Bar, Event, Progress};
use crate::{json, parsed};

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
#[serde(tag = "of", deny_unknown_fields)]
enum Told {
    Store {
        name: StoreName,
        event: Event,
    },
    Chain {
        name: String,
        event: Event,
    },
    /// What the chain lacks once a fetch of it has ended, whole or not.
    Lacks {
        chain: String,
        objects: u64,
    },
}

/// What has a line, in the order the lines are drawn.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Synced {
    Store(StoreName),
    Chain(String),
}

impl Synced {
    fn label(&self) -> String {
        match self {
            Synced::Store(name) => label(*name).to_owned(),
            Synced::Chain(name) => format!("the chain {name}"),
        }
    }
}

#[derive(Serialize, PartialEq)]
#[serde(tag = "type")]
enum Line {
    Syncing {
        said: String,
        done: u64,
        needed: u64,
    },
    Waiting {
        said: String,
    },
}

/// Each sync, and what each chain lacks.
#[wasm_bindgen]
#[derive(Default)]
pub struct Bars {
    progress: Progress<Synced>,
    lacks: BTreeMap<String, u64>,
}

#[wasm_bindgen]
impl Bars {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Bars {
        Bars::default()
    }

    /// `told` (`{of: "Store" | "Chain", name, event}`, the event as `progress::Event` spells
    /// it, or `{of: "Lacks", chain, objects}`) moves a sync; answers the lines to draw, the
    /// stores' before the chains' (`{type: "Syncing", said, done, needed}`, then `{type:
    /// "Waiting", said}`), or `undefined` when they did not move.
    pub fn told(&mut self, told: &str) -> Result<Option<String>, JsError> {
        let told = parsed("a sync's event", told)?;
        let was = self.lines();
        match told {
            Told::Store { name, event } => self.progress.step(Synced::Store(name), event),
            Told::Chain { name, event } => self.progress.step(Synced::Chain(name), event),
            Told::Lacks { chain, objects: 0 } => {
                self.lacks.remove(&chain);
            }
            Told::Lacks { chain, objects } => {
                self.lacks.insert(chain, objects);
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
    fn lines(&self) -> Vec<Line> {
        let bars = self.progress.bars();
        let waiting = self
            .lacks
            .iter()
            .filter(|(chain, _)| {
                let chain = Synced::Chain((*chain).clone());
                bars.iter().all(|(synced, _)| *synced != chain)
            })
            .map(|(chain, &objects)| {
                let (noun, verb) = if objects == 1 {
                    ("object", "is")
                } else {
                    ("objects", "are")
                };
                Line::Waiting {
                    said: format!(
                        "{objects} {noun} of the chain {chain} {verb} not on this device yet"
                    ),
                }
            })
            .collect::<Vec<_>>();
        bars.into_iter()
            .map(|(synced, bar)| Line::Syncing {
                said: format!("Syncing {} · {}", synced.label(), amount(bar)),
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
            r#"[{"type":"Syncing","said":"Syncing the inbox · 2 of 40 KB","done":2000,"needed":40000},{"type":"Syncing","said":"Syncing conversations · 0.4 of 1.1 MB","done":400000,"needed":1100000}]"#
        );
    }
}
