use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::secretary::{Call, SecretarySurface};
use crate::verb::Verb;
use suzatary_base::reference::ProposalRef;
use suzatary_base::refusal::{Refusal, shown};
use suzatary_conversations::secretary::store::{Decision, Entry, Settle};
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_inbox::secretary::proposer::Proposer;
use suzatary_inbox::secretary::responded::Withdrawal;
use suzatary_lines::secretary::transcript;

/// Withdraw one of the triage agent's cards, with the reason recorded.
pub struct TriageWithdraw;

#[derive(Deserialize, JsonSchema)]
pub struct TriageWithdrawArgs {
    card: String,
    why: String,
    /// The triage card filed later that asks the same.
    replaced_by: Option<String>,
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
        card; only the owner's tap does.";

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
        let not_triage = || {
            Refusal::not_found(format!(
                "{} is no card of the triage agent's that nobody has answered",
                shown(&args.card)
            ))
        };
        let object = fold
            .objects()
            .find(|object| object.asked.asked == card)
            .filter(|object| {
                object.asked.proposer == Proposer::Triage
                    && matches!(
                        object.reading,
                        suzatary_inbox::secretary::inbox_reading::Reading::Standing
                    )
            })
            .ok_or_else(not_triage)?;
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
        let chain = match &object.asked.proposal {
            Proposal::Changes(changeset) => changeset.chain().to_owned(),
            Proposal::Email(_)
            | Proposal::Forward(_)
            | Proposal::Act(_)
            | Proposal::Remember { .. }
            | Proposal::Decide(_) => return Err(not_triage()),
        };
        inbox::withdraw_unanswered(
            caps.inbox,
            &object.id,
            &transcript::writer(),
            caps.clock.now(),
            withdrawal,
        )?;
        let reviewed = card.to_string();
        transcript::push(
            caps.conversations,
            call.conversation,
            &Entry::Reviewed {
                at: caps.clock.now(),
                chain,
                batch: reviewed.clone(),
                decision: Decision::Settled {
                    how: Settle::Rejected,
                    objects: suzatary_conversations::nonempty::NonEmpty::of(vec![reviewed.clone()])
                        .ok_or_else(|| Refusal::internal("one card"))?,
                },
                why: suzatary_memory::secretary::words::Words::kept(why.clone()),
            },
        )?;
        Ok(json!({
            "withdrawn": reviewed,
            "why": why,
            "next": "It no longer stands and leaves the owner's Inbox.",
        }))
    }
}
