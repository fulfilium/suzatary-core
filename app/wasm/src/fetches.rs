//! The content fetch of `suzatary_store::replica::fetch` at the tab: each event a method, the
//! effects out as JSON. `atOnce` is how many answers may be out, which the host reads from the
//! connection's protocol at each event.

use serde::{Deserialize, Serialize};
use suzatary_api::query::MOST_HASHES;
use suzatary_api::routes::MOST_CONTENT_BYTES;
use suzatary_store::replica::fetch::{
    Answer, AskId, Bar, Bounds, Effect, Event, Fetch, Found, Lane, Node, ReadId, Recency, Settled,
    Shown,
};
use ts_rs::TS;
use wasm_bindgen::prelude::*;

use crate::{json, parsed, refused};

/// One store's content fetch.
#[wasm_bindgen]
pub struct Fetches {
    fetch: Fetch,
}

/// A node as the host gives it: `at` is when its object was written, or null for structure.
#[derive(Deserialize)]
struct Given {
    name: String,
    size: u64,
    at: Option<String>,
}

/// What the host performs: read `names` from the device (their rows, or for `Ahead` only which it
/// holds), ask the box for them, move the bar, or settle the waits of `names`, which came or failed
/// by the event this call reported.
#[derive(Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum FetchEffect {
    Read {
        #[ts(type = "number")]
        read: u64,
        lane: Lane,
        names: Vec<String>,
    },
    Ask {
        #[ts(type = "number")]
        ask: u64,
        lane: Lane,
        names: Vec<String>,
    },
    Bar {
        bar: Bar,
        #[ts(type = "number")]
        bytes: u64,
    },
    Settle {
        names: Vec<String>,
        came: bool,
    },
}

fn lane_of(text: &str) -> Result<Lane, JsError> {
    match text {
        "First" => Ok(Lane::First),
        "Behind" => Ok(Lane::Behind),
        "Ahead" => Ok(Lane::Ahead),
        _ => Err(refused(format!("no lane {text}"))),
    }
}

fn print(effect: Effect) -> FetchEffect {
    match effect {
        Effect::Read {
            read: ReadId(read),
            lane,
            names,
        } => FetchEffect::Read { read, lane, names },
        Effect::Ask {
            ask: AskId(ask),
            lane,
            names,
        } => FetchEffect::Ask { ask, lane, names },
        Effect::Bar(bar, bytes) => FetchEffect::Bar { bar, bytes },
        Effect::Settle { names, how } => FetchEffect::Settle {
            names,
            came: how == Settled::Came,
        },
    }
}

impl Fetches {
    fn step(&mut self, at_once: u32, event: Event) -> Result<String, JsError> {
        let fx = self
            .fetch
            .step(at_once as usize, event)
            .map_err(|u| refused(u.to_string()))?;
        json(&fx.into_iter().map(print).collect::<Vec<_>>())
    }
}

#[wasm_bindgen]
impl Fetches {
    /// A fetch within the box's bounds on one content answer.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Fetches {
        Fetches {
            fetch: Fetch::new(Bounds {
                most_names: MOST_HASHES,
                most_bytes: MOST_CONTENT_BYTES as u64,
            }),
        }
    }

    /// The most names one answer holds.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn most_names(&self) -> u32 {
        u32::try_from(MOST_HASHES).unwrap_or(u32::MAX)
    }

    /// The most bytes one answer holds, by the sizes its names were given with.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn most_bytes(&self) -> u32 {
        u32::try_from(MOST_CONTENT_BYTES).unwrap_or(u32::MAX)
    }

    /// A fetch of `nodes` (`[{name, size, at}]`) begun in `lane`; `lacking` (`[name]`) are those
    /// the reader lacks.
    pub fn begin(
        &mut self,
        lane: &str,
        nodes: &str,
        lacking: &str,
        at_once: u32,
    ) -> Result<String, JsError> {
        let nodes: Vec<Given> = parsed("nodes", nodes)?;
        let event = Event::Begin {
            lane: lane_of(lane)?,
            nodes: nodes
                .into_iter()
                .map(|g| Node {
                    name: g.name,
                    size: g.size,
                    recency: g.at.map_or(Recency::Structure, Recency::Written),
                })
                .collect(),
            lacking: parsed("lacking", lacking)?,
        };
        self.step(at_once, event)
    }

    /// The read `read` ended: `held` (`[name]`) are the names the device held.
    pub fn read(&mut self, read: u32, held: &str, at_once: u32) -> Result<String, JsError> {
        let found = Found::Held(parsed("held", held)?);
        self.step(
            at_once,
            Event::Read {
                read: ReadId(u64::from(read)),
                found,
            },
        )
    }

    /// The read `read` failed.
    pub fn read_failed(&mut self, read: u32, at_once: u32) -> Result<String, JsError> {
        self.step(
            at_once,
            Event::Read {
                read: ReadId(u64::from(read)),
                found: Found::Failed,
            },
        )
    }

    /// The answer `ask` came, admitted and kept.
    pub fn answered(&mut self, ask: u32, at_once: u32) -> Result<String, JsError> {
        self.step(
            at_once,
            Event::Answered {
                ask: AskId(u64::from(ask)),
                answer: Answer::Came,
            },
        )
    }

    /// The answer `ask` failed.
    pub fn failed(&mut self, ask: u32, at_once: u32) -> Result<String, JsError> {
        self.step(
            at_once,
            Event::Answered {
                ask: AskId(u64::from(ask)),
                answer: Answer::Failed,
            },
        )
    }

    /// The page was shown or hidden.
    pub fn shown(&mut self, on: bool, at_once: u32) -> Result<String, JsError> {
        let s = if on { Shown::Shown } else { Shown::Hidden };
        self.step(at_once, Event::Shown(s))
    }
}

impl Default for Fetches {
    fn default() -> Self {
        Fetches::new()
    }
}
