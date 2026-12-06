//! Proposals: the inbox, and the owner's answers to one proposal.

use super::executor::{Gate, Order};
use crate::secretary::routes::{self as secretary_routes, TapAnswer};
use axum::Json;
use suzatary_api::wire::Reasoning;
use suzatary_api::wire::Tapping;
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::reference::ProposalRef;
use suzatary_base::refusal::Refusal;
use suzatary_inbox::secretary::executor::Sink;
use suzatary_inbox::secretary::inbox::{self, ProposalId};
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_inbox::secretary::sending::performs;
use suzatary_inbox::secretary::tap_answer::TapAnswer as Stored;
use suzatary_lines::secretary::conversations;
use suzatary_signatures::signatures::Endorsement;
use suzatary_signatures::signatures::Tap;
use suzatary_topics::wire::topics as wire;

use super::body::{Body, MAX_ACT_BYTES};
use super::call::Call;
use super::guard::Reader;
use super::params::{Asked, Params};
use super::secretary::conversation_named;
use super::{Chained, State};
use prodrome_data::sign;

pub(crate) struct Drawn {
    id: ConversationId,
    indices: Vec<usize>,
}

/// `GET …/<id>/drawn?indices=<n>,…`: the proposals named, drawn in one read.
pub(crate) fn drawn(
    call: &Call<Reader, Drawn, ()>,
) -> Result<Json<suzatary_api::wire::DrawnPayload>, Refusal> {
    let Drawn { id, indices } = &call.params;
    call.state
        .with_cards(|caps, cards| secretary_routes::drawn(caps, cards, id, indices))
        .map(Json)
}

/// The owner's answer to a tap: a line and at most one extra, or the tap of the card's fix.
pub(crate) enum Answer {
    Tap { note: String, answer: TapAnswer },
    Fix,
}

impl Params for ProposalRef {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        let id = conversation_named(asked)?;
        let text = asked.segment("index")?;
        let index = text
            .parse()
            .map_err(|_| Refusal::not_found(format!("proposal {text} is not an index")))?;
        Ok(Self {
            conversation: id,
            index,
        })
    }
}

impl Params for Drawn {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        let id = conversation_named(asked)?;
        let Some(asked) = asked.query("indices").filter(|text| !text.is_empty()) else {
            return Err(Refusal::bad_request(
                "name the proposals to draw: ?indices=<n>,…",
            ));
        };
        let indices = asked
            .split(',')
            .map(|text| {
                text.parse()
                    .map_err(|_| Refusal::bad_request(format!("proposal {text} is not an index")))
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { id, indices })
    }
}

impl Body for Answer {
    const CAP: usize = MAX_ACT_BYTES;

    /// The value is read once into a [`suzatary_base::capability::Secret`], and the body dropped
    /// with this call; a blank value, and a body naming two of `value`, `always` and
    /// `endorsement`, are refused.
    type Wire = Tapping;

    fn parse(tapping: Tapping, _: &State) -> Result<Self, Refusal> {
        let Tapping {
            note,
            value,
            always,
            endorsement,
            fix,
        } = tapping;
        if fix {
            return if note.is_empty() && value.is_none() && !always && endorsement.is_none() {
                Ok(Answer::Fix)
            } else {
                Err(Refusal::bad_request("a fix's tap carries nothing else"))
            };
        }
        let endorsement = endorsement.as_ref().map(endorsement_of).transpose()?;
        // The store trims what it keeps: a blank value would reach it as nothing.
        if value
            .as_ref()
            .is_some_and(|value| value.expose().trim().is_empty())
        {
            return Err(Refusal::bad_request(
                "value is empty: there is nothing to keep",
            ));
        }
        let answer = match (value, always, endorsement) {
            (None, false, None) => TapAnswer::Plain,
            (Some(value), false, None) => TapAnswer::Value(value),
            (None, true, None) => TapAnswer::Always,
            (None, false, Some(endorsement)) => TapAnswer::Endorsed(endorsement),
            (Some(_), true, _) | (Some(_), _, Some(_)) | (_, true, Some(_)) => {
                return Err(Refusal::bad_request(
                    "a tap carries at most one of value, always and endorsement",
                ));
            }
        };
        Ok(Answer::Tap { note, answer })
    }
}

fn endorsement_of(endorsing: &suzatary_api::wire::Endorsing) -> Result<Endorsement, Refusal> {
    Ok(Endorsement {
        key: sign::PublicKey::new(&endorsing.key)
            .map_err(|e| Refusal::bad_request(format!("endorsement.key: {e}")))?,
        signature: sign::Signature::new(&endorsing.signature)
            .map_err(|e| Refusal::bad_request(format!("endorsement.signature: {e}")))?,
    })
}

impl Body for Reasoning {
    const CAP: usize = MAX_ACT_BYTES;

    type Wire = Self;

    fn parse(reasoning: Self, _: &State) -> Result<Self, Refusal> {
        Ok(reasoning)
    }
}

/// The card's id and what it proposes, read as the tap route reads them: a card that no longer
/// stands is refused here, before any tap of it is written.
fn standing(state: &State, card: &ProposalRef) -> Result<(ProposalId, Proposal), Refusal> {
    state.with_cards(|caps, _| {
        let stored = conversations::read(caps.secretary.conversations, &card.conversation)?;
        let fold = inbox::fold(caps.secretary.inbox)?;
        let standing = stored.standing(card.index, &fold)?;
        Ok((
            standing.object.id.clone(),
            standing.object.asked.proposal.clone(),
        ))
    })
}

/// The owner's tap, written as the inbox's object and performed by the executor's one function
/// where the run's own decision allows it. A card the run still has to look at, or has not yet
/// read, is answered as it stands, and the loop performs the tap once it has looked.
fn tapped(
    state: &State,
    tap: &Tap,
    card: &ProposalRef,
    answer: Stored,
    order: &Order<'_>,
) -> Result<wire::ConversationPayload, Refusal> {
    let (id, proposal) = standing(state, card)?;
    let performing = matches!(answer, Stored::Perform { .. });
    if performing {
        performs(tap, &proposal)?;
    }
    state.started()?;
    state.file_tap(tap, &id, answer)?;
    if performing && matches!(state.gate(&id)?, Gate::Held) {
        return state
            .with_cards(|caps, cards| secretary_routes::newest(caps, cards, &card.conversation));
    }
    state
        .perform(tap, card, order)
        .map(|after| after.conversation)
}

/// A value or an endorsement writes no tap, so it may not reach a mail card the executor still
/// has to look at.
fn untapped(
    state: &State,
    tap: &Tap,
    card: &ProposalRef,
    order: &Order<'_>,
) -> Result<wire::ConversationPayload, Refusal> {
    let (_, proposal) = standing(state, card)?;
    if let Sink::Filed { .. } = Sink::of(&proposal) {
        return Err(Refusal::conflict(
            "a mail card is answered by a plain tap, which the box checks Sent for before it sends",
        ));
    }
    state
        .perform(tap, card, order)
        .map(|after| after.conversation)
}

/// `POST …/proposals/<n>/tap`: perform one proposal, the one irreversible route. A plain tap or an
/// `always` is written as a `Tapped` first; a value, an endorsement and a fix still carry what
/// no stored tap holds, so they are performed without one.
pub(crate) fn tap(
    call: &Call<Tap, ProposalRef, Answer>,
) -> Result<Json<wire::ConversationPayload>, Refusal> {
    let (state, card, tap) = (&call.state, &call.params, &call.guard);
    match &call.body {
        Answer::Tap {
            note,
            answer: answer @ (TapAnswer::Plain | TapAnswer::Always),
        } => {
            let always = matches!(answer, TapAnswer::Always);
            let stored = Stored::Perform {
                note: note.clone(),
                always,
            };
            tapped(state, tap, card, stored, &Order::Tap { note, answer })
        }
        Answer::Tap { note, answer } => untapped(state, tap, card, &Order::Tap { note, answer }),
        // A fix performs the card that connects, never the mail card it unblocks.
        Answer::Fix => state
            .perform(tap, card, &Order::Fix)
            .map(|after| after.conversation),
    }
    .map(Json)
}

/// `POST …/proposals/<n>/dismiss`: say no, and say why.
pub(crate) fn dismiss(
    call: &Call<Tap, ProposalRef, Reasoning>,
) -> Result<Json<wire::ConversationPayload>, Refusal> {
    let reason = call.body.reason.as_str();
    let stored = Stored::Dismiss {
        reason: reason.to_owned(),
    };
    tapped(
        &call.state,
        &call.guard,
        &call.params,
        stored,
        &Order::Dismiss { reason },
    )
    .map(Json)
}

/// `POST …/proposals/<n>/acknowledge`: the owner checked Sent for a send that may have gone.
pub(crate) fn acknowledge(
    call: &Call<Tap, ProposalRef, ()>,
) -> Result<Json<wire::ConversationPayload>, Refusal> {
    let card = &call.params;
    call.state
        .with_cards(|caps, cards| secretary_routes::acknowledge(caps, &call.guard, cards, card))
        .map(Json)
}

/// `POST …/proposals/<n>/drop`: let a coding session go, with a required reason.
pub(crate) fn drop_session(
    call: &Call<Tap, ProposalRef, Reasoning>,
) -> Result<Json<wire::ConversationPayload>, Refusal> {
    let reason = call.body.reason.as_str();
    let stored = Stored::Drop {
        reason: reason.to_owned(),
    };
    tapped(
        &call.state,
        &call.guard,
        &call.params,
        stored,
        &Order::Drop { reason },
    )
    .map(Json)
}
