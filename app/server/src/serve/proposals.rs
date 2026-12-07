//! Proposals: the cards a conversation draws, and the key a card that takes a value is answered
//! under. The owner's answers are objects of the inbox, which the executor performs.

use crate::secretary::routes as secretary_routes;
use axum::Json;
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::reference::ProposalRef;
use suzatary_base::refusal::Refusal;
use suzatary_inbox::secretary::inbox;
use suzatary_lines::secretary::conversations;

use super::Chained;
use super::call::Call;
use super::guard::Reader;
use super::params::{Asked, Params};
use super::secretary::conversation_named;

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
