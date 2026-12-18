//! What a person decided on this device, as the journal keeps it: an answer or an ask whose event
//! is a function of the decision alone. A typed value is sealed to the card's key when the
//! decision is made, so the journal never holds it.

use prodrome_data::event::{Actor, canonical};
use prodrome_data::instant::datetime_of;
use prodrome_wasm_exports::wire::parse_instant;
use std::collections::BTreeMap;
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::inbox_event::{InboxEvent, Said};
use suzatary_inbox::secretary::sealed_value::CardPublic;
use suzatary_inbox::secretary::tap_answer::TapAnswer;

use suzatary_store::replica::journal::{self, Hold, Seen, Tried, reading};
use suzatary_stores::asks::{AskEvent, read, waits};
use suzatary_topics::wire::topics::CardStanding;
use wasm_bindgen::prelude::*;

use crate::Proposals;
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
/// `tried`, its `hold` and what the store says (`Seen`), all as JSON, and the clock `now`; `why` of a failed try passes through.
#[wasm_bindgen]
pub fn decision_reading(tried: &str, seen: &str, hold: &str, now: f64) -> Result<String, JsError> {
    let tried: Tried<serde_json::Value> = parsed("tried", tried)?;
    let seen: Seen = parsed("seen", seen)?;
    let hold: Hold = parsed("hold", hold)?;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a clock in milliseconds, far inside i64"
    )]
    let now = now.round() as i64;
    json(&reading(&tried, &seen, hold, now))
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

#[wasm_bindgen]
impl Proposals {
    /// Whether the card `decision` answers no longer asks, or is gone. Throws where the inbox does not read.
    pub fn card_ended(&self, decision: &str) -> Result<bool, JsError> {
        let Decision::Answer { proposal, .. } = parsed("a decision", decision)? else {
            return Err(refused("an ask has no card"));
        };
        let id = ProposalId::new(&proposal).map_err(|e| refused(format!("proposal: {e}")))?;
        Ok(self.fold()?.get(&id).is_none_or(|object| {
            !suzatary_topics::secretary::readings::state(&object.reading)
                .0
                .asks()
        }))
    }
}

/// Why a decision could not be made into an object, as the page's journal keeps it. A store that does
/// not read is a delay; a decision the core will not spell is a loss. The core's own words of either name
/// objects by hash and stay in the journal and the device's report.
#[derive(serde::Deserialize)]
#[serde(tag = "type")]
pub(crate) enum Why {
    Unreadable {},
    Spelling {},
}

/// A journal's standing of a decision as a card says it: a delay reads as a decision kept.
pub(crate) fn card_standing(standing: journal::Standing<Why>) -> CardStanding {
    match standing {
        journal::Standing::Kept
        | journal::Standing::Unmade {
            why: Why::Unreadable {},
            ..
        } => CardStanding::Kept {},
        journal::Standing::Unmade {
            why: Why::Spelling {},
            ..
        } => CardStanding::Unmade {},
        journal::Standing::Held { until } => CardStanding::Held { until },
        journal::Standing::Sending => CardStanding::Sending {},
        journal::Standing::AwaitingTrust => CardStanding::AwaitingTrust {},
        journal::Standing::Refused { why } => CardStanding::Refused { why },
        journal::Standing::Taken => CardStanding::Taken {},
    }
}

/// The standings of the cards this device holds a decision on, `{proposal: Standing}`, as the
/// journal's page reads them.
pub(crate) fn card_standings(
    own: BTreeMap<String, journal::Standing<Why>>,
) -> BTreeMap<String, CardStanding> {
    own.into_iter()
        .map(|(proposal, standing)| (proposal, card_standing(standing)))
        .collect()
}
