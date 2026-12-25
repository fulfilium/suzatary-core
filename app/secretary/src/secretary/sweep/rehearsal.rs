//! A sweep that writes no card: the same round over the same list, counting what it would.

use super::evidence::Evidence;
use super::{Bound, Heard, Run, hear};
use crate::secretary::Secretary;
use crate::secretary::surface::SecretaryCall;
use crate::secretary::verb_answer::VerbAnswer;
use crate::verb::{Chained, Request};
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::refusal::Refusal;
use suzatary_connect::deployment::Deployment;
use suzatary_connect::settings::Settables;

/// Numbers alone, so a rehearsal over a private list can be shown to anyone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DryRun {
    pub open: usize,
    /// How many had later mail before the round's bound.
    pub considered: usize,
    /// How many had their mail laid before the model.
    pub in_round: usize,
    pub candidates: usize,
    /// The length in characters of the user turn; zero when no model was asked.
    pub turn_chars: usize,
    pub cards: usize,
    /// How many of the cards rest on each kind of evidence; a card may rest on more than one.
    pub on_mail: usize,
    pub on_twin: usize,
    pub on_over: usize,
    /// The standing cards shown with later mail, and how many of them the round would end.
    pub standing: usize,
    pub ended: usize,
}

/// Runs the round [`super::pass`] runs, filing and ending no card. `caps.conversations` takes the
/// round's transcript, so the caller hands it stores of its own to throw away.
pub fn dry_run(
    caps: &Secretary<'_>,
    deployment: &Deployment,
    settables: &Settables,
    chains: &[Bound<'_>],
    system: &str,
    sends_as: &[String],
) -> Result<Run<DryRun>, Refusal> {
    let step = |id: &ConversationId, request: Request<SecretaryCall>, sent| {
        if let SecretaryCall::CardSettled(_) = &request.call {
            return Ok(VerbAnswer::from(serde_json::json!({ "ended": true })));
        }
        let SecretaryCall::ProposeChanges(Chained(args)) = &request.call else {
            return crate::secretary::run(deployment, settables, chains, id, request, sent);
        };
        crate::secretary::calling(
            deployment,
            settables,
            chains,
            id,
            request.chain.as_deref(),
            sent,
            |call| args.built(call),
        )
        .map(|_| VerbAnswer::from(serde_json::json!({ "proposed": true })))
    };
    Ok(
        match hear(caps, deployment, settables, chains, system, sends_as, &step)? {
            Run::Done(heard) => Run::Done(counted(&heard)),
            Run::Paused(limited) => Run::Paused(limited),
        },
    )
}

fn counted(heard: &Heard) -> DryRun {
    let resting = |on: fn(&Evidence) -> bool| {
        heard
            .claims
            .iter()
            .filter(|claim| claim.rests.as_slice().iter().any(on))
            .count()
    };
    DryRun {
        open: heard.list.todos().count(),
        considered: heard.list.considered,
        in_round: heard.list.with_mail().count(),
        candidates: heard.list.with_mail().map(|listed| listed.mail.len()).sum(),
        turn_chars: heard.turn_chars,
        cards: heard.claims.len(),
        on_mail: resting(|evidence| matches!(evidence, Evidence::Mail(_))),
        on_twin: resting(|evidence| matches!(evidence, Evidence::Twin(_))),
        on_over: resting(|evidence| matches!(evidence, Evidence::Over)),
        standing: heard.list.cards.len(),
        ended: heard.ended.len(),
    }
}
