//! Proposals: the inbox, and the owner's answers to one proposal.

use super::executor::Order;
use crate::secretary::routes::{self as secretary_routes, TapAnswer};
use axum::Json;
use suzatary_api::wire::Tapping;
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::reference::ProposalRef;
use suzatary_base::refusal::Refusal;
use suzatary_inbox::secretary::executor::Sink;
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::proposal::Proposal;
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

/// `GET …/proposals/<n>/key`: the public half of the key the card takes its value under, which a
/// first read draws and keeps. A card that takes no value, or that no tap performs any more, has
/// none.
pub(crate) fn key(
    call: &Call<Reader, ProposalRef, ()>,
) -> Result<Json<suzatary_api::wire::SealTo>, Refusal> {
    let (state, card) = (&call.state, &call.params);
    let keys = state
        .card_keys
        .as_deref()
        .ok_or_else(|| Refusal::conflict("this box keeps no card keys"))?;
    let (id, takes_value) = state.with_cards(|caps, _| {
        let stored = conversations::read(caps.secretary.conversations, &card.conversation)?;
        let fold = inbox::fold(caps.secretary.inbox)?;
        let standing = stored.standing(card.index, &fold)?;
        Ok((
            standing.object.id.clone(),
            standing.object.reading.performs() && standing.object.asked.proposal.takes_value(),
        ))
    })?;
    if !takes_value {
        return Err(Refusal::conflict("this card takes no value"));
    }
    let public = keys
        .public(&id)
        .map_err(|e| Refusal::conflict(e.to_string()))?;
    Ok(Json(suzatary_api::wire::SealTo {
        key: public.print(),
    }))
}

/// What a tap that is no tap object carries: a typed value or a device's endorsement beside a
/// line, or the tap of the card's fix. A plain tap, a dismissal and a drop are objects the tab
/// posts to the inbox.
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
    /// with this call; a blank value, a body naming both a value and an endorsement, and a body
    /// naming neither are refused.
    type Wire = Tapping;

    fn parse(tapping: Tapping, _: &State) -> Result<Self, Refusal> {
        let Tapping {
            note,
            value,
            endorsement,
            fix,
        } = tapping;
        if fix {
            return if note.is_empty() && value.is_none() && endorsement.is_none() {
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
        let answer = match (value, endorsement) {
            (Some(value), None) => TapAnswer::Value(value),
            (None, Some(endorsement)) => TapAnswer::Endorsed(endorsement),
            (Some(_), Some(_)) => {
                return Err(Refusal::bad_request(
                    "a tap carries at most one of value and endorsement",
                ));
            }
            (None, None) => {
                return Err(Refusal::bad_request(
                    "a plain tap is an object the tab posts to the inbox",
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

/// What the card proposes, read as the tap route reads it: a card that no longer stands is
/// refused here, before anything is performed.
fn standing(state: &State, card: &ProposalRef) -> Result<Proposal, Refusal> {
    state.with_cards(|caps, _| {
        let stored = conversations::read(caps.secretary.conversations, &card.conversation)?;
        let fold = inbox::fold(caps.secretary.inbox)?;
        let standing = stored.standing(card.index, &fold)?;
        Ok(standing.object.asked.proposal.clone())
    })
}

/// A value or an endorsement writes no tap, so it may not reach a mail card the executor still
/// has to look at.
fn untapped(
    state: &State,
    tap: &Tap,
    card: &ProposalRef,
    order: &Order<'_>,
) -> Result<wire::ConversationPayload, Refusal> {
    let proposal = standing(state, card)?;
    if let Sink::Filed { .. } = Sink::of(&proposal) {
        return Err(Refusal::conflict(
            "a mail card is answered by a plain tap, which the box checks Sent for before it sends",
        ));
    }
    state
        .perform(tap, card, order)
        .map(|after| after.conversation)
}

/// `POST …/proposals/<n>/tap`: perform one proposal with a value or an endorsement, or its fix.
/// A plain tap, a dismissal and a drop are objects of the inbox the executor performs.
pub(crate) fn tap(
    call: &Call<Tap, ProposalRef, Answer>,
) -> Result<Json<wire::ConversationPayload>, Refusal> {
    let (state, card, tap) = (&call.state, &call.params, &call.guard);
    match &call.body {
        Answer::Tap { note, answer } => untapped(state, tap, card, &Order::Tap { note, answer }),
        // A fix performs the card that connects, never the mail card it unblocks.
        Answer::Fix => state
            .perform(tap, card, &Order::Fix)
            .map(|after| after.conversation),
    }
    .map(Json)
}
