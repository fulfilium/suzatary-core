//! The asks store as a tab holds it: what the tab asks of the box, and how the box answered.

use prodrome_data::event::{Actor, Hash, canonical};
use prodrome_data::instant::datetime_of;
use prodrome_wasm_exports::wire::parse_instant;
use suzatary_memory::secretary::memory::FactId;
use suzatary_signatures::devices::PushToken;
use suzatary_stores::asks::{Answer, Ask, AskEvent, SecretHandle, Standing, latest, read, waits};
use suzatary_triage::mail::watch::WatchId;
use wasm_bindgen::prelude::*;

use crate::{json, parsed, refused};

crate::object_rows::objects_store!(Asks = AskEvent, written, unread);

/// What a page asks, as the web spells it.
#[derive(serde::Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
enum Spelled {
    Forget {
        fact: u64,
    },
    Retract {
        node: String,
    },
    CancelWatch {
        watch: String,
    },
    Register {
        platform: suzatary_signatures::devices::Platform,
        token: String,
    },
    Build {
        todo: String,
    },
    Replace {
        handle: String,
    },
}

/// An ask a page draws, as the web spells it: a push token is the shell's, no page's.
#[derive(serde::Serialize)]
#[serde(tag = "type")]
enum Drawing {
    Forget { fact: u64 },
    Retract { node: String },
    CancelWatch { watch: String },
    Build { todo: String },
}

impl Drawing {
    fn of(ask: &Ask) -> Option<Self> {
        match ask {
            Ask::Forget { fact } => Some(Drawing::Forget { fact: fact.0 }),
            Ask::Retract { node } => Some(Drawing::Retract {
                node: node.to_hex(),
            }),
            Ask::CancelWatch { watch } => Some(Drawing::CancelWatch {
                watch: watch.as_str().to_owned(),
            }),
            Ask::Build { todo } => Some(Drawing::Build {
                todo: todo.to_string(),
            }),
            Ask::Register { .. } | Ask::Replace { .. } => None,
        }
    }
}

/// Where an ask stands, as the web reads it.
#[derive(serde::Serialize)]
#[serde(tag = "type")]
enum Said {
    Waiting,
    Done,
    Found,
    Declined { reason: String },
    Conflict,
}

/// The ask a page spelled, parsed once.
fn ask_of(ask: &str) -> Result<Ask, JsError> {
    Ok(match parsed("an ask", ask)? {
        Spelled::Forget { fact } => Ask::Forget { fact: FactId(fact) },
        Spelled::Retract { node } => Ask::Retract {
            node: Hash::new(node).map_err(|e| refused(format!("node: {e}")))?,
        },
        Spelled::CancelWatch { watch } => Ask::CancelWatch {
            watch: WatchId::new(&watch).map_err(|e| refused(format!("watch: {e}")))?,
        },
        Spelled::Register { platform, token } => Ask::Register {
            platform,
            token: PushToken::new(&token).map_err(|e| refused(format!("token: {e}")))?,
        },
        Spelled::Build { todo } => Ask::Build {
            todo: todo.parse().map_err(|e| refused(format!("todo: {e}")))?,
        },
        Spelled::Replace { handle } => Ask::Replace {
            handle: SecretHandle::new(&handle).map_err(|e| refused(format!("handle: {e}")))?,
        },
    })
}

/// The ask `ask` (a [`Spelled`] as JSON) as an event of the asks store. `at` is the caller's claim
/// and nothing clamps it.
#[wasm_bindgen]
pub fn ask_event(ask: &str, at: &str, actor: &str) -> Result<String, JsError> {
    let ask = ask_of(ask)?;
    let at = parse_instant("at", at).map_err(refused)?;
    let at = datetime_of(at).map_err(|e| refused(format!("at: {e}")))?;
    let actor = Actor::new(actor).map_err(|e| refused(format!("actor: {e}")))?;
    Ok(canonical(&AskEvent::asked(ask, at, actor)))
}

/// What a page reads of the asks: `{asked: [..]}`, each ask with its latest asking's name and where
/// that stands.
#[derive(serde::Serialize)]
struct Asked {
    asked: Vec<Drawn>,
}

#[derive(serde::Serialize)]
struct Drawn {
    act: Drawing,
    asking: String,
    standing: Said,
}

#[wasm_bindgen]
impl Asks {
    /// Whether the latest asking of `ask` waits for the box's answer, so asking again is no new ask.
    pub fn waits(&self, ask: &str) -> Result<bool, JsError> {
        let ask = ask_of(ask)?;
        let reading = self.0.reading()?.read().map_err(refused)?;
        Ok(waits(&read(reading.nodes), &ask))
    }

    /// Every ask a page draws, each content once, as its latest asking stands: waiting where no
    /// answer rests on it, or the box's answer. A page reads its own acts out of it, and a later
    /// asking of one content replaces the earlier in it.
    pub fn asked(&self) -> Result<String, JsError> {
        let reading = self.0.reading()?.read().map_err(refused)?;
        let held = read(reading.nodes);
        let drawn: Vec<Drawn> = latest(&held)
            .into_iter()
            .filter_map(|held| {
                Some(Drawn {
                    act: Drawing::of(&held.ask)?,
                    asking: held.name.to_hex(),
                    standing: match &held.standing {
                        Standing::Waiting => Said::Waiting,
                        Standing::Answered(Answer::Done) => Said::Done,
                        Standing::Answered(Answer::Found) => Said::Found,
                        Standing::Answered(Answer::Declined { reason }) => Said::Declined {
                            reason: reason.clone(),
                        },
                        Standing::Conflict => Said::Conflict,
                    },
                })
            })
            .collect();
        json(&Asked { asked: drawn })
    }
}
