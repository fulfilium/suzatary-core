use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::secretary::review;
use crate::secretary::{Call, SecretarySurface, bound_named};
use crate::verb::Verb;
use suzatary_base::reference::ProposalRef;
use suzatary_base::refusal::{Refusal, shown};
use suzatary_base::zone::Moment;
use suzatary_conversations::secretary::store::Decision;
use suzatary_inbox::secretary::correction::{Correction, Restated};
use suzatary_inbox::secretary::inbox;
use suzatary_topics::secretary::filed;

/// Correct one of the triage agent's cards, which then waits for the same tap.
pub struct TriageCorrect;

#[derive(Deserialize, JsonSchema)]
pub struct TriageCorrectArgs {
    card: String,
    /// What was wrong on the card, and which source or todo settles it.
    why: String,
    /// The changes that should say something else.
    #[serde(default)]
    changes: Vec<Restated>,
    /// The numbers of the changes that change nothing, which go.
    #[serde(default)]
    drop: Vec<usize>,
    /// The card's own `why`, said again without the mistake.
    reason: Option<String>,
}

impl Verb for TriageCorrect {
    type Surface = SecretarySurface;
    type Args = TriageCorrectArgs;
    type Answer = Value;
    const NAME: &'static str = "triage_correct";
    const DESCRIPTION: &'static str = "CORRECT one of the triage agent's open cards that should \
        stand but says something wrong. The corrected card takes its place in the owner's \
        Inbox, about the same todo and with the same sources, and waits for the same tap.\n\n\
        `card` is its reference as `triage_cards` prints it (`proposal:triage/<n>`); `why` is \
        REQUIRED: what was wrong, and which source or todo settles it. `changes` names each \
        change by its number in the card's `acts` and gives only the fields that should say \
        something else, each one a field that change states already: `body`, `detail`, \
        `detail_append`, `rationale`, `waiting_on`, `cycle_from_priority` and \
        `cycle_to_priority` of an add or an update, `note` of a record, and `levels` (goal to \
        level, `0.7` or `0.7/0.4`), `due` and `why` of a change to what the todo moves. `drop` \
        lists the numbers of changes that change nothing. `reason` replaces the card's own \
        `why`, where the mistake stands there too.\n\n\
        You cannot name another todo, add a change or a source, or make a change of another \
        kind. A card is corrected once until the agent adds to it, and never after the owner \
        has tapped it. When the sources and the todos do not settle it, leave the card.";

    fn run(call: &Call<'_>, args: TriageCorrectArgs) -> Result<Value, Refusal> {
        let why = args.why.trim();
        if why.is_empty() {
            return Err(Refusal::bad_request(
                "say why: what was wrong on the card, and what settles it",
            ));
        }
        let card: ProposalRef = args
            .card
            .trim()
            .parse()
            .map_err(|failed| Refusal::bad_request(format!("card: {failed}")))?;
        let caps = call.caps;
        let fold = inbox::fold(caps.inbox)?;
        let (_, changeset) = filed::standing_card(&fold, &card)?;
        let bound = bound_named(call.chains, changeset.chain()).ok_or_else(|| {
            Refusal::not_found(format!(
                "this box serves no chain named {}",
                shown(changeset.chain())
            ))
        })?;
        let at = caps.clock.now();
        let (chain, building) = bound.building(Moment {
            at,
            zone: call.deployment.zone,
        })?;
        let corrected = filed::TriageCards::new(caps.conversations, caps.inbox).correct(
            at,
            &card,
            &Correction {
                changes: args.changes,
                drop: args.drop,
                reason: args.reason,
            },
            &chain,
            &building,
        )?;
        review::decided(
            caps,
            call.conversation,
            &corrected,
            changeset,
            Decision::Held,
            why,
        )?;
        Ok(json!({
            "corrected": card.to_string(),
            "card": corrected.to_string(),
            "why": why,
            "next": "The corrected card waits for the owner's tap in place of the old one. Say \
                     in a few words what you corrected.",
        }))
    }
}
