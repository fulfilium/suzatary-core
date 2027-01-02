use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::secretary::review;
use crate::secretary::{Call, SecretarySurface};
use crate::verb::Verb;
use suzatary_base::reference::ProposalRef;
use suzatary_base::refusal::Refusal;
use suzatary_conversations::secretary::store::{Decision, Settle};
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::proposer::Proposer;
use suzatary_inbox::secretary::responded::Withdrawal;
use suzatary_inbox::secretary::turn::Turn;
use suzatary_topics::secretary::filed::reviewed;

/// Withdraw one of the triage agent's cards, with the reason recorded, or hand a card the box
/// refused back to the owner with what they can do.
pub struct TriageWithdraw;

#[derive(Deserialize, JsonSchema)]
pub struct TriageWithdrawArgs {
    card: String,
    why: String,
    /// The triage card filed later that asks the same.
    replaced_by: Option<String>,
    /// For a card with `refused` alone: what the owner can do, in a sentence.
    instead: Option<String>,
}

impl Verb for TriageWithdraw {
    type Surface = SecretarySurface;
    type Args = TriageWithdrawArgs;
    type Answer = Value;
    const NAME: &'static str = "triage_withdraw";
    const DESCRIPTION: &'static str = "WITHDRAW one of the triage agent's open cards, so it leaves \
        the owner's Inbox unperformed. `card` is its reference as `triage_cards` prints it \
        (`proposal:triage/<n>`); `why` is REQUIRED and recorded.\n\n\
        Withdraw a DUPLICATE (a card that restates a todo already open, or another card), \
        noise, and a reprice with no new fact. When a later triage card asks the same, name it \
        in `replaced_by` (`proposal:triage/<n>`): that card is then the owner's question, and \
        no undo of this one is offered. The agent cannot file a withdrawn request again at \
        another price on the same sources, and the next brief offers the owner each withdrawal \
        back as a card that applies it after all; when in doubt, leave it. A card the owner has \
        tapped, even one whose tap failed, is his and cannot be withdrawn. You cannot perform a \
        card; only the owner's tap does.\n\n\
        A card with `refused` is one the owner said yes to and the box did not take. When you \
        cannot write it again with `triage_correct`, name it here: `why` then says in plain words \
        why it could not be done, and `instead`, REQUIRED, what they can do. The owner reads both \
        on the card, once, and can answer it. Name no file, no table and no todo id.";

    fn run(call: &Call<'_>, args: TriageWithdrawArgs) -> Result<Value, Refusal> {
        let why = args.why.trim().to_owned();
        if why.is_empty() {
            return Err(Refusal::bad_request(
                "say why: the reason is the whole of what the owner reads back",
            ));
        }
        let card: ProposalRef = args
            .card
            .trim()
            .parse()
            .map_err(|failed| Refusal::bad_request(format!("card: {failed}")))?;
        let replaced_by: Option<ProposalRef> = args
            .replaced_by
            .as_deref()
            .map(|by| {
                by.trim()
                    .parse()
                    .map_err(|failed| Refusal::bad_request(format!("replaced_by: {failed}")))
            })
            .transpose()?;
        let caps = call.caps;
        let fold = inbox::fold(caps.inbox)?;
        let object = reviewed(&fold, &card)?;
        let instead = args
            .instead
            .as_deref()
            .map(str::trim)
            .filter(|said| !said.is_empty());
        if object.turn() == Turn::Secretary {
            let (Some(instead), None) = (instead, &replaced_by) else {
                return Err(Refusal::bad_request(
                    "the owner said yes to this card and the box refused it: say in `instead` \
                     what they can do, and name no `replaced_by`",
                ));
            };
            let by = suzatary_lines::secretary::transcript::writer();
            inbox::tell(caps.inbox, &object.id, &by, caps.clock.now(), &why, instead)?;
            review::decided(caps, call.conversation, object, Decision::Held, &why)?;
            return Ok(json!({
                "told": card.to_string(),
                "why": why,
                "instead": instead,
                "next": "The card waits for the owner again with your words on it.",
            }));
        }
        if instead.is_some() {
            return Err(Refusal::bad_request(
                "`instead` is for a card the box refused, and nobody has answered this one",
            ));
        }
        let withdrawal = match replaced_by {
            None => Withdrawal::NoLongerNeeded { why: why.clone() },
            Some(by) => {
                fold.objects()
                    .find(|other| {
                        other.asked.asked == by && other.asked.proposer == Proposer::Triage
                    })
                    .filter(|other| other.asked.asked != card)
                    .ok_or_else(|| {
                        Refusal::not_found(format!("replaced_by: {by} is no other triage card"))
                    })?;
                Withdrawal::Replaced { by }
            }
        };
        inbox::withdraw_unanswered(
            caps.inbox,
            &object.id,
            &suzatary_lines::secretary::transcript::writer(),
            caps.clock.now(),
            withdrawal,
        )?;
        let reviewed = card.to_string();
        let decision = Decision::Settled {
            how: Settle::Rejected,
            objects: suzatary_conversations::nonempty::NonEmpty::of(vec![reviewed.clone()])
                .ok_or_else(|| Refusal::internal("one card"))?,
        };
        review::decided(caps, call.conversation, object, decision, &why)?;
        Ok(json!({
            "withdrawn": reviewed,
            "why": why,
            "next": "It no longer stands and leaves the owner's Inbox.",
        }))
    }
}
