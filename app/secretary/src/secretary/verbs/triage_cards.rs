use serde_json::{Map, Value, json};

use crate::secretary::{Bound, Call, SecretarySurface, bound_named};
use crate::verb::{NoArgs, Verb};
use suzatary_base::refusal::Refusal;
use suzatary_inbox::secretary::changes;
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::inbox::Object;
use suzatary_inbox::secretary::inbox_reading::Words;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_services::plugin::Release;
use suzatary_topics::secretary::filed::in_review;

/// Every card the triage agent filed that still waits for the owner, and every card the box refused.
pub struct TriageCards;

impl Verb for TriageCards {
    type Surface = SecretarySurface;
    type Args = NoArgs;
    type Answer = Value;
    const NAME: &'static str = "triage_cards";
    const DESCRIPTION: &'static str = "EVERY OPEN CARD THE TRIAGE AGENT FILED, on every chain, as the \
        owner's Inbox draws it: the card's reference, the agent's `why` and `sources`, and \
        every change as a readable diff — what is being added, completed, cancelled, \
        repriced or reworded, and the before and after of each field.\n\n\
        A card holds every act the agent asked for about ONE todo, in order: `acts` numbers \
        them and gives what each states, as `triage_correct` names them. \
        `pending_todo` on a row means it records an outcome for a todo only ANOTHER card \
        would put on the chain. Only the owner's tap performs a card; you may withdraw one \
        with `triage_withdraw` and correct one with `triage_correct`.\n\n\
        A card with `refused` is one the owner said YES to and the box did not take, whoever \
        filed it, and `refused` is why. It waits for you and not for the owner: write it again \
        with `triage_correct`, or, where `written_again_already` is true or it cannot be done, \
        say with `triage_withdraw` what the owner can do.";

    fn run(call: &Call<'_>, _: NoArgs) -> Result<Value, Refusal> {
        Ok(answered(&listed(call.chains, call.deployment)?))
    }
}

/// Every card a review settles ([`in_review`]).
pub fn standing(
    inbox: &dyn suzatary_store::store::Prodrome<suzatary_inbox::secretary::inbox_event::InboxEvent>,
) -> Result<Vec<Object>, Refusal> {
    Ok(inbox::fold(inbox)?
        .objects()
        .filter(|object| in_review(object))
        .cloned()
        .collect())
}

/// Every card a review settles, a change of todos drawn against its chain as the tap would build it.
pub fn listed(
    chains: &[Bound<'_>],
    deployment: &suzatary_connect::deployment::Deployment,
) -> Result<Vec<Value>, Refusal> {
    let Some(first) = chains.first() else {
        return Ok(Vec::new());
    };
    let caps = &first.caps;
    let now = suzatary_base::zone::Moment {
        at: caps.clock.now(),
        zone: deployment.zone,
    };
    standing(caps.inbox)?
        .iter()
        .map(|object| {
            let mut row = asks(object, chains, now)?;
            row.insert("card".to_owned(), json!(object.asked.asked.to_string()));
            row.insert("why".to_owned(), json!(object.asked.reasons.why()));
            let sources = object.asked.reasons.sources().iter();
            row.insert(
                "sources".to_owned(),
                sources.map(ToString::to_string).collect::<Vec<_>>().into(),
            );
            if let Some(reason) = object.refused() {
                row.insert("refused".to_owned(), json!(reason));
                row.insert(
                    "written_again_already".to_owned(),
                    json!(!object.rewritable()),
                );
            }
            Ok(Value::Object(row))
        })
        .collect()
}

/// What `object` asks for, in the fields of its kind.
fn asks(
    object: &Object,
    chains: &[Bound<'_>],
    now: suzatary_base::zone::Moment,
) -> Result<Map<String, Value>, Refusal> {
    let changeset = match &object.asked.proposal {
        Proposal::Changes(changeset) => changeset,
        Proposal::Email(draft) => {
            return Ok(Map::from_iter([(
                "mail".to_owned(),
                json!({ "to": draft.to, "subject": draft.subject, "body": draft.body }),
            )]));
        }
        asked @ (Proposal::Forward(_)
        | Proposal::Act(_)
        | Proposal::Remember(_)
        | Proposal::Decide(_)) => {
            return Ok(Map::from_iter([(
                "asks".to_owned(),
                json!(asked.headline(|_| Words::Unread, Release::none())),
            )]));
        }
    };
    let (rows, problem) = match bound_named(chains, changeset.chain()) {
        None => (
            Vec::new(),
            format!("this box serves no chain named {}", changeset.chain()),
        ),
        Some(bound) => {
            let (preview, building) = bound.building(now)?;
            changes::shown(changeset, &preview, &building).into_parts()
        }
    };
    let acts = changeset.acts().iter().zip(1..);
    Ok(Map::from_iter([
        ("chain".to_owned(), json!(changeset.chain())),
        (
            "acts".to_owned(),
            acts.map(|(act, change)| json!({ "change": change, "states": act }))
                .collect::<Vec<_>>()
                .into(),
        ),
        ("changes".to_owned(), json!(rows)),
        ("problem".to_owned(), json!(problem)),
    ]))
}

/// What the verb answers over `listed`: the cards, and what to do with them.
#[must_use]
pub fn answered(listed: &[Value]) -> Value {
    json!({
        "cards": listed,
        "next": "First settle each card with `refused`: write it again with triage_correct, or \
                 tell the owner with triage_withdraw and `instead`. Withdraw a duplicate or noise with triage_withdraw, naming the card and saying \
                 WHY. Correct a mistake that the sources or the todos settle with \
                 triage_correct. Leave every other card for the owner's tap, and say in your \
                 answer which ones you left and why. When in doubt, leave it.",
    })
}
