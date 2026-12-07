//! The asks store as a tab holds it: what the tab asks of the box, and how the box answered.

use prodrome_data::event::{Actor, Hash, canonical};
use prodrome_data::instant::datetime_of;
use prodrome_data::schema::Schema as _;
use prodrome_wasm_exports::wire::parse_instant;
use suzatary_memory::secretary::memory::FactId;
use suzatary_signatures::devices::PushToken;
use suzatary_stores::asks::{Answer, Ask, AskEvent, Standing, read};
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

/// `{name, event}`: the ask `ask` (a [`Spelled`] as JSON) as an event of the asks store, and the name
/// it holds there. `at` is the caller's claim and nothing clamps it.
#[wasm_bindgen]
pub fn ask_event(ask: &str, at: &str, actor: &str) -> Result<String, JsError> {
    let ask = match parsed("an ask", ask)? {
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
    };
    let at = parse_instant("at", at).map_err(refused)?;
    let at = datetime_of(at).map_err(|e| refused(format!("at: {e}")))?;
    let actor = Actor::new(actor).map_err(|e| refused(format!("actor: {e}")))?;
    let event = AskEvent::asked(ask, at, actor);
    json(&serde_json::json!({ "name": event.key().as_str(), "event": canonical(&event) }))
}

#[wasm_bindgen]
impl Asks {
    /// Where the ask `name` stands: waiting where no answer rests on it, or the box's answer.
    pub fn standing(&self, name: &str) -> Result<String, JsError> {
        let name = Hash::new(name.to_owned()).map_err(|e| refused(format!("name: {e}")))?;
        let reading = self.0.reading()?.read().map_err(refused)?;
        let said = read(reading.nodes)
            .into_iter()
            .find(|held| held.name == name)
            .map_or(Said::Waiting, |held| match held.standing {
                Standing::Waiting => Said::Waiting,
                Standing::Answered(Answer::Done) => Said::Done,
                Standing::Answered(Answer::Found) => Said::Found,
                Standing::Answered(Answer::Declined { reason }) => Said::Declined { reason },
                Standing::Conflict => Said::Conflict,
            });
        json(&said)
    }
}
