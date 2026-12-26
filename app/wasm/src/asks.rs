//! The asks store as a tab holds it: what the tab asks of the box, and how the box answered.

use prodrome_data::event::Hash;
use prodrome_data::schema::Schema as _;
use sha2::{Digest as _, Sha256};
use suzatary_memory::secretary::memory::FactId;
use suzatary_signatures::devices::PushToken;
use suzatary_stores::asks::{Answer, Ask, AskEvent, SecretHandle, Standing, latest, read};
use suzatary_triage::mail::watch::WatchId;
use wasm_bindgen::prelude::*;

use crate::{json, refused};

crate::object_rows::objects_store!(Asks = AskEvent, written, unread);

/// What a page asks, as the web spells it.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub(crate) enum Spelled {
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

/// An ask a page draws, as the web spells it. A push token is the shell's, no page's, so a page
/// reads its SHA-256 alone, in hex.
#[derive(serde::Serialize)]
#[serde(tag = "type")]
enum Drawing {
    Forget { fact: u64 },
    Retract { node: String },
    CancelWatch { watch: String },
    Build { todo: String },
    Register { digest: String },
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
            Ask::Register { token, .. } => Some(Drawing::Register {
                digest: hex::encode(Sha256::digest(token.as_str())),
            }),
            Ask::Replace { .. } => None,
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
pub(crate) fn ask_from(spelled: Spelled) -> Result<Ask, JsError> {
    Ok(match spelled {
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

    /// Each change of this device that asked what the box has not answered. Until then the box has
    /// not had its last word on it, so no reading ends it.
    pub(crate) fn open_asks(&self) -> Result<Vec<String>, JsError> {
        if self.0.own_names().next().is_none() {
            return Ok(Vec::new());
        }
        let reading = self.0.reading()?.read().map_err(refused)?;
        let waiting: Vec<Hash> = read(reading.nodes)
            .into_iter()
            .filter(|held| held.standing == Standing::Waiting)
            .map(|held| held.name)
            .collect();
        self.0
            .own_changes(|event| waiting.contains(event.key()))
            .map_err(|e| refused(e.to_string()))
    }
}
