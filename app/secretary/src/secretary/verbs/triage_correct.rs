use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::secretary::review;
use crate::secretary::{Call, SecretarySurface, bound_named};
use crate::verb::Verb;
use suzatary_base::capability::Datetime;
use suzatary_base::reference::ProposalRef;
use suzatary_base::refusal::{Refusal, shown};
use suzatary_base::zone::Moment;
use suzatary_conversations::secretary::store::Decision;
use suzatary_inbox::secretary::changes;
use suzatary_inbox::secretary::correction::{Correction, Restated, RestatedMail, said_again};
use suzatary_inbox::secretary::inbox::{self, Object};
use suzatary_inbox::secretary::proposal::{Proposal, Reasons};
use suzatary_inbox::secretary::turn::Turn;
use suzatary_topics::secretary::filed;

/// Correct one of the triage agent's cards, which then waits for the same tap, or write a card the
/// box refused again.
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
    /// What a refused mail should say instead.
    mail: Option<RestatedMail>,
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
        A card with `refused` is one the owner said yes to and the box did not take: write it \
        again so that the box takes it, whoever filed it. Every field above holds, and the \
        title of a situation is its `body`, the words of a note its `note`. When the card then \
        does the same to the same todos and reads the same, the owner's yes holds and the box \
        makes it; anything else asks them again. Of a refused mail you can say the `subject` \
        and the `body` again in `mail`, and it always asks again. A card is written again once.\n\n\
        You cannot name another todo, add a change or a source, or make a change of another \
        kind. A card is corrected once until the agent adds to it, and never after the owner \
        has tapped it. When the sources and the todos do not settle it, leave the card.";

    fn run(call: &Call<'_>, args: TriageCorrectArgs) -> Result<Value, Refusal> {
        let why = args.why.trim().to_owned();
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
        let at = caps.clock.now();
        let corrected = filed::correct(caps.conversations, caps.inbox, at, &card, |old| {
            written(call, at, args, old)
        })?;
        let fold = inbox::fold(caps.inbox)?;
        let now = fold
            .objects()
            .find(|object| object.asked.asked == corrected)
            .ok_or_else(|| Refusal::internal(format!("{corrected} was filed and is not there")))?;
        review::decided(caps, call.conversation, now, Decision::Held, &why)?;
        Ok(json!({
            "corrected": card.to_string(),
            "card": corrected.to_string(),
            "why": why,
            "next": match now.turn() {
                Turn::Box => "It is the same change, so the owner's yes holds and the box makes \
                              it now. Say nothing of it unless they ask.",
                Turn::Person | Turn::Secretary | Turn::Nobody =>
                    "The corrected card waits for the owner's tap in place of the old one. Say \
                     in a few words what you corrected.",
            },
        }))
    }
}

/// What `old` asks once `args` are written over it, built as the tap would build it.
fn written(
    call: &Call<'_>,
    at: Datetime,
    args: TriageCorrectArgs,
    old: &Object,
) -> Result<(Proposal, Reasons), Refusal> {
    let TriageCorrectArgs {
        card: _,
        why: _,
        changes,
        drop,
        mail,
        reason,
    } = args;
    match (&old.asked.proposal, mail) {
        (Proposal::Changes(changeset), None) => {
            let bound = bound_named(call.chains, changeset.chain()).ok_or_else(|| {
                Refusal::not_found(format!(
                    "this box serves no chain named {}",
                    shown(changeset.chain())
                ))
            })?;
            let (chain, building) = bound.building(Moment {
                at,
                zone: call.deployment.zone,
            })?;
            let correction = Correction {
                changes,
                drop,
                reason,
            };
            let (changeset, reasons) =
                correction.of(changeset, &old.asked.reasons, &chain, &building)?;
            changes::events_of(&changeset, &chain, &building)?;
            Ok((Proposal::Changes(changeset), reasons))
        }
        (Proposal::Email(draft), Some(mail)) if changes.is_empty() && drop.is_empty() => Ok((
            Proposal::Email(mail.of(draft)),
            said_again(&old.asked.reasons, reason.as_deref())?,
        )),
        (Proposal::Changes(_) | Proposal::Email(_), _) => Err(Refusal::bad_request(
            "`changes` and `drop` are for a change of todos, and `mail` for a mail",
        )),
        (
            Proposal::Forward(_) | Proposal::Act(_) | Proposal::Remember(_) | Proposal::Decide(_),
            _,
        ) => Err(Refusal::bad_request(
            "this card cannot be written again here: tell the owner with `triage_withdraw` and \
             `instead`",
        )),
    }
}
