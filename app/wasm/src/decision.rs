//! What a person decided on this device, as the journal keeps it: a card answer or an ask, spelled
//! once, at the tap, so that the event it makes is a function of the decision alone.
//!
//! A value the person typed is sealed to the card's key when the decision is made, so the journal
//! holds the sealed bytes and never the value.

use prodrome_data::event::{Actor, canonical};
use prodrome_data::instant::datetime_of;
use prodrome_wasm_exports::wire::parse_instant;
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::inbox_event::{InboxEvent, Said};
use suzatary_inbox::secretary::sealed_value::CardPublic;
use suzatary_inbox::secretary::tap_answer::TapAnswer;
use suzatary_store::replica::journal::{Seen, Tried, reading};
use suzatary_stores::asks::{AskEvent, read, waits};
use wasm_bindgen::prelude::*;

use crate::asks::{Asks, Spelled, ask_from};
use crate::seal::Drawn;
use crate::{json, parsed, refused};

/// A decision as the journal keeps its print. `at` is the caller's claim and nothing clamps it.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
enum Decision {
    Answer {
        proposal: String,
        at: String,
        actor: String,
        answer: TapAnswer,
    },
    Ask {
        ask: Spelled,
        at: String,
        actor: String,
    },
}

/// What a page says of a card's answer: a typed value is named with the key it is sealed to.
#[derive(serde::Deserialize)]
#[serde(untagged)]
enum Taking {
    Typed(Typed),
    Plain(TapAnswer),
}

#[derive(serde::Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
enum Typed {
    Value {
        note: String,
        to: String,
        value: String,
    },
}

fn instant(at: &str) -> Result<prodrome_data::literal::Datetime, JsError> {
    let at = parse_instant("at", at).map_err(refused)?;
    datetime_of(at).map_err(|e| refused(format!("at: {e}")))
}

impl Decision {
    /// The event this decision is as an object of its store.
    fn event(&self) -> Result<String, JsError> {
        match self {
            Decision::Answer {
                proposal,
                at,
                actor,
                answer,
            } => Ok(canonical(&InboxEvent {
                proposal: ProposalId::new(proposal)
                    .map_err(|e| refused(format!("proposal: {e}")))?,
                at: instant(at)?,
                actor: Actor::new(actor).map_err(|e| refused(format!("actor: {e}")))?,
                said: Said::Tapped(answer.clone()),
            })),
            Decision::Ask { ask, at, actor } => Ok(canonical(&AskEvent::asked(
                ask_from(ask.clone())?,
                instant(at)?,
                Actor::new(actor).map_err(|e| refused(format!("actor: {e}")))?,
            ))),
        }
    }

    /// Printed once the event it makes is known to be spellable.
    fn printed(self) -> Result<String, JsError> {
        self.event()?;
        serde_json::to_string(&self).map_err(|e| refused(e.to_string()))
    }
}

/// The decision of answering the card `proposal` with `tap`, as its print. A typed value is sealed
/// to the card's key with the 32 bytes `entropy` holds.
#[wasm_bindgen]
pub fn decide_answer(
    proposal: &str,
    at: &str,
    actor: &str,
    tap: &str,
    entropy: &[u8],
) -> Result<String, JsError> {
    let answer = match parsed("a tap", tap)? {
        Taking::Plain(answer) => answer,
        Taking::Typed(Typed::Value { note, to, value }) => {
            let card = ProposalId::new(proposal).map_err(|e| refused(format!("proposal: {e}")))?;
            let to = CardPublic::parse(&to).map_err(|e| refused(e.to_string()))?;
            let drawn = Drawn(std::sync::Mutex::new(entropy.to_vec()));
            let sealed = to
                .seal(
                    &card,
                    &suzatary_base::capability::Secret::new(&value),
                    &drawn,
                )
                .map_err(refused)?;
            TapAnswer::Value { note, sealed }
        }
    };
    Decision::Answer {
        proposal: proposal.to_owned(),
        at: at.to_owned(),
        actor: actor.to_owned(),
        answer,
    }
    .printed()
}

/// The decision of the ask `ask` (a page's spelling of it, as JSON).
#[wasm_bindgen]
pub fn decide_ask(ask: &str, at: &str, actor: &str) -> Result<String, JsError> {
    Decision::Ask {
        ask: parsed("an ask", ask)?,
        at: at.to_owned(),
        actor: actor.to_owned(),
    }
    .printed()
}

/// The event `decision` (a print of [`decide_answer`] or [`decide_ask`]) is as an object.
#[wasm_bindgen]
pub fn decision_event(decision: &str) -> Result<String, JsError> {
    parsed::<Decision>("a decision", decision)?.event()
}

/// Where a decision stands and what its store's next settling does with it, from the row's
/// `tried` and what the store says (`Seen`), both as JSON; `why` of a failed try passes through.
#[wasm_bindgen]
pub fn decision_reading(tried: &str, seen: &str) -> Result<String, JsError> {
    let tried: Tried<serde_json::Value> = parsed("tried", tried)?;
    let seen: Seen = parsed("seen", seen)?;
    json(&reading(&tried, &seen))
}

#[wasm_bindgen]
impl Asks {
    /// Whether the latest asking of the ask `decision` makes still waits for the box's answer, so
    /// asking again is no new ask and the box already holds what the decision says.
    pub fn waits_for(&self, decision: &str) -> Result<bool, JsError> {
        let Decision::Ask { ask, .. } = parsed("a decision", decision)? else {
            return Err(refused("an answer is no ask"));
        };
        let ask = ask_from(ask)?;
        let reading = self.0.reading()?.read().map_err(refused)?;
        Ok(waits(&read(reading.nodes), &ask))
    }
}
