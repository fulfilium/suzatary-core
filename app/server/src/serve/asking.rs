//! The executor's pass over the asks: each ask no answer rests on is performed once and answered
//! once.
//!
//! An ask names an effect on a store the box alone holds, and the effect says whether it stands:
//! an ask whose effect stands already is answered `Found` and performs nothing, so a run that
//! died between the effect and its answer does not repeat it. No lock is held while an effect
//! runs; the asks' lock covers the question "does it still wait?" and the append of the answer.

use prodrome_data::event::{Actor, Hash};
use prodrome_data::literal::Datetime;
use suzatary_base::refusal::Refusal;
use suzatary_inbox::secretary::executor::Act;
use suzatary_signatures::signatures::Tap;
use suzatary_store::store::{Prodrome as _, Reads as _};
use suzatary_stores::asks::{self, Answer, Ask, AskEvent, Effect, Standing};
use suzatary_triage::mail::watch;

use super::State;

/// Perform what the asks hold and no answer rests on; whether one waits on a read that failed.
pub(super) fn pass(state: &State) -> Result<bool, Refusal> {
    let held = asks::read(&state.asks.nodes()?);
    let due = asks::due(&held, |ask| look(state, ask));
    let caps = state.first.caps;
    for (held, act) in &due.acts {
        let answer = match act {
            Act::Record(answer) => answer.clone(),
            Act::Perform => match perform(state, &held.ask, &held.actor) {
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
fn look(state: &State, ask: &Ask) -> Effect {
    let caps = state.first.caps;
    let stands = |read: Result<bool, Refusal>| match read {
        Ok(true) => Effect::Stands,
        Ok(false) => Effect::Absent,
        Err(_) => Effect::Unread,
    };
    match ask {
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
    }
}

/// The effect of `ask`, as the route it replaces performed it, for the actor that asked.
fn perform(state: &State, ask: &Ask, by: &Actor) -> Result<(), Refusal> {
    let caps = state.first.caps;
    let now = caps.secretary.clock.now();
    match ask {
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
    }
}

/// Write `answer` to the ask `name`, if it still waits for one.
fn record(state: &State, name: &Hash, answer: Answer, at: Datetime) -> Result<(), Refusal> {
    let _held = state.asks.locked()?;
    let waits = asks::read(&state.asks.nodes()?)
        .iter()
        .any(|held| held.name == *name && held.standing == Standing::Waiting);
    if waits {
        state
            .asks
            .append(AskEvent::answered(name.clone(), answer, at))?;
    }
    Ok(())
}
