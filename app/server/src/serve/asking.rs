//! The executor's pass over the asks: each ask no answer rests on is performed once and answered
//! once.
//!
//! An ask names an effect on a store the box alone holds, and the effect says whether it stands:
//! an ask whose effect stands already is answered `Found` and performs nothing, so a run that
//! died between the effect and its answer does not repeat it. No lock is held while an effect
//! runs; the asks' lock covers the question "does it still wait?" and the append of the answer.

use prodrome_data::event::Hash;
use prodrome_data::literal::Datetime;
use suzatary_base::refusal::Refusal;
use suzatary_inbox::secretary::executor::Act;
use suzatary_inbox::secretary::inbox;
use suzatary_signatures::devices;
use suzatary_signatures::signatures::Tap;
use suzatary_store::store::{Prodrome as _, Reads as _};
use suzatary_stores::asks::{self, Answer, Ask, AskEvent, Effect, Held, Standing};
use suzatary_topics::secretary::build;
use suzatary_triage::mail::watch;

use super::State;
use crate::secretary::routes;
use suzatary_cards::secretary::fixes;

/// Perform what the asks hold and no answer rests on; whether one waits on a read that failed.
pub(super) fn pass(state: &State) -> Result<bool, Refusal> {
    let held = asks::read(&state.asks.nodes()?);
    let due = asks::due(&held, |held| look(state, held));
    let caps = state.first.caps;
    #[cfg(feature = "fixture")]
    let switch = switch::read();
    for (held, act) in &due.acts {
        #[cfg(feature = "fixture")]
        if matches!(act, Act::Perform) {
            match &switch {
                switch::Switch::Answer => {}
                switch::Switch::Hold => return Ok(true),
                switch::Switch::Refuse(words) => {
                    let answer = Answer::Declined {
                        reason: words.clone(),
                    };
                    if let Err(refusal) =
                        record(state, &held.name, answer, caps.secretary.clock.now())
                    {
                        tracing::warn!(ask = %held.name, refused = %refusal, "executor: an ask is not answered");
                    }
                    continue;
                }
            }
        }
        let answer = match act {
            Act::Record(answer) => answer.clone(),
            Act::Perform => match perform(state, held) {
                Ok(()) => Answer::Done,
                Err(refusal) => Answer::Declined {
                    reason: refusal.message().to_owned(),
                },
            },
        };
        if let Err(refusal) = record(state, &held.name, answer, caps.secretary.clock.now()) {
            tracing::warn!(ask = %held.name, refused = %refusal, "executor: an ask is not answered");
        }
    }
    Ok(due.waiting)
}

/// Whether the effect of `ask` stands now.
fn look(state: &State, held: &Held) -> Effect {
    let caps = state.first.caps;
    let stands = |read: Result<bool, Refusal>| match read {
        Ok(true) => Effect::Stands,
        Ok(false) => Effect::Absent,
        Err(_) => Effect::Unread,
    };
    match &held.ask {
        Ask::Forget { fact } => stands(
            caps.secretary
                .memories
                .reads()
                .read()
                .map(|memory| memory.forgotten.iter().any(|gone| gone.id == *fact)),
        ),
        Ask::Retract { node } => stands(
            caps.secretary
                .memories
                .digests
                .reads()
                .retractions()
                .map(|retracted| retracted.contains(node)),
        ),
        Ask::CancelWatch { watch: id } => {
            let now = prodrome_data::instant::instant_of(caps.secretary.clock.now());
            stands(
                watch::open(caps.secretary.watches, now)
                    .map(|open| open.iter().all(|waiting| waiting.id != *id)),
            )
        }
        Ask::Register { platform, token } => match signing_key(state, held) {
            Some(key) => stands(
                devices::holds(caps.devices, &held.actor, *platform, token, &key)
                    .map_err(Refusal::from),
            ),
            None => Effect::Unread,
        },
        Ask::Build { todo } => match inbox::fold(caps.secretary.inbox) {
            Ok(fold) if build::filed_by(&fold, todo, &held.name) => Effect::Stands,
            Ok(_) => Effect::Absent,
            Err(_) => Effect::Unread,
        },
        // A handle no card may ask for is absent, so the perform declines it in the route's words.
        Ask::Replace { handle } => match inbox::fold(caps.secretary.inbox) {
            Ok(fold) => stands(state.with_cards(|_, cards| {
                Ok(routes::replaceable(cards, handle)
                    .is_ok_and(|name| fixes::is_replacing(&name, &fold)))
            })),
            Err(_) => Effect::Unread,
        },
    }
}

/// The effect of `ask`, for the actor that asked.
fn perform(state: &State, held: &Held) -> Result<(), Refusal> {
    let caps = state.first.caps;
    let now = caps.secretary.clock.now();
    let by = &held.actor;
    match &held.ask {
        Ask::Forget { fact } => caps.secretary.memories.forget(*fact, now, by).map(drop),
        Ask::Retract { node } => caps
            .secretary
            .memories
            .hold()?
            .retract(node, now, &Tap::of_stored(by.clone()))
            .map(drop),
        Ask::CancelWatch { watch: id } => watch::cancel(
            caps.secretary.watches,
            id,
            prodrome_data::instant::instant_of(now),
        ),
        Ask::Register { platform, token } => {
            let key = signing_key(state, held)
                .ok_or_else(|| Refusal::forbidden("the ask carries no signature of a device"))?;
            devices::register(caps.devices, by, *platform, token, now, &key)
        }
        Ask::Build { todo } => {
            let project = state.project()?;
            let plan_store = project.as_ref().map(|project| &project.chain);
            state.with_cards(|caps, cards| {
                routes::build(caps, by, cards, todo, plan_store, &held.name)
            })
        }
        Ask::Replace { handle } => {
            state.with_cards(|caps, cards| routes::replace(caps, cards, handle))?;
            state.heard(&suzatary_base::conversation_id::SETUP);
            Ok(())
        }
    }
}

/// Write `answer` to the ask `name`, if it still waits for one.
fn record(state: &State, name: &Hash, answer: Answer, at: Datetime) -> Result<(), Refusal> {
    let _held = state.asks.locked()?;
    let waits = asks::read(&state.asks.nodes()?)
        .iter()
        .any(|held| held.name == *name && held.standing == Standing::Waiting);
    if waits {
        state.asks.append(AskEvent::answered(*name, answer, at))?;
    }
    Ok(())
}

/// The device key that signed `held`, which a registration names so that revoking the key drops
/// its tokens; `None` while no signature of the ask has arrived.
fn signing_key(state: &State, held: &Held) -> Option<prodrome_data::sign::PublicKey> {
    let graph = state.asks.graph().ok()?;
    asks::signers(graph.dag(), &held.name).into_iter().next()
}

/// A browser test's switch on the executor, read at each pass from the file `E2E_ASKS_SWITCH` names:
/// empty answers as usual, `hold` leaves each ask waiting until the file changes, and
/// `refuse <words>` declines each ask in those words.
#[cfg(feature = "fixture")]
mod switch {
    pub(super) enum Switch {
        Answer,
        Hold,
        Refuse(String),
    }

    pub(super) fn read() -> Switch {
        let Some(path) = std::env::var_os("E2E_ASKS_SWITCH") else {
            return Switch::Answer;
        };
        let text = std::fs::read_to_string(path).unwrap_or_default();
        match text.trim().split_once(' ') {
            Some(("refuse", words)) => Switch::Refuse(words.to_owned()),
            _ if text.trim() == "hold" => Switch::Hold,
            _ => Switch::Answer,
        }
    }
}
