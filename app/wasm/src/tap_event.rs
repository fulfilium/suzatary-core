//! The owner's tap as an event of the inbox, spelled in the tab so that it can be sealed with no
//! network; the box's door judges every tap it is given.

use prodrome_data::event::{Actor, canonical};
use prodrome_data::instant::datetime_of;
use prodrome_wasm_exports::wire::parse_instant;
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::inbox_event::{InboxEvent, Said};
use suzatary_inbox::secretary::sealed_value::CardPublic;
use suzatary_inbox::secretary::tap_answer::TapAnswer;
use wasm_bindgen::prelude::*;

use crate::seal::Drawn;
use crate::{parsed, refused};

/// `answer` is a `TapAnswer` as JSON; `at` is the caller's claim and nothing clamps it.
#[wasm_bindgen]
pub fn tap_event(proposal: &str, at: &str, actor: &str, answer: &str) -> Result<String, JsError> {
    let at = parse_instant("at", at).map_err(refused)?;
    let at = datetime_of(at).map_err(|e| refused(format!("at: {e}")))?;
    let answer: TapAnswer = parsed("a tap", answer)?;
    Ok(canonical(&InboxEvent {
        proposal: ProposalId::new(proposal).map_err(|e| refused(format!("proposal: {e}")))?,
        at,
        actor: Actor::new(actor).map_err(|e| refused(format!("actor: {e}")))?,
        said: Said::Tapped(answer),
    }))
}

/// `value` sealed to the one-time key `to` (64 hex) of the card `proposal`, with the 32 bytes the
/// tab drew: the `sealed` field of a value tap, which the tab's own inbox holds in place of the
/// value.
#[wasm_bindgen]
pub fn seal_value(
    proposal: &str,
    to: &str,
    value: &str,
    entropy: &[u8],
) -> Result<String, JsError> {
    let card = ProposalId::new(proposal).map_err(|e| refused(format!("proposal: {e}")))?;
    let to = CardPublic::parse(to).map_err(|e| refused(e.to_string()))?;
    let drawn = Drawn(std::sync::Mutex::new(entropy.to_vec()));
    to.seal(
        &card,
        &suzatary_base::capability::Secret::new(value),
        &drawn,
    )
    .map(|sealed| sealed.print())
    .map_err(refused)
}
