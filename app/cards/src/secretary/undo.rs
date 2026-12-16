//! The undo of the secretary's withdrawals: a withdrawn card never stands again, so the brief
//! offers each back as an [`Act::Restore`] card while its changes still build.

use suzatary_base::capability::Datetime;
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::reference::{ProposalRef, Reference};
use suzatary_base::refusal::Refusal;
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::changes::{Changeset, Shown};
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::inbox::{Fold, Object, Price};
use suzatary_inbox::secretary::inbox_event::InboxEvent;
use suzatary_inbox::secretary::proposal::{Proposal, Reasons};
use suzatary_inbox::secretary::proposer::Proposer;
use suzatary_inbox::secretary::responded::{Responded, Withdrawal};
use suzatary_store::store::Prodrome;
use suzatary_topics::secretary::filed::{self, Filing};

/// How far back a brief looks for withdrawals: the brief's own cadence.
const DAY_SECONDS: i64 = 24 * 60 * 60;

/// What the person reads on the card: the secretary's own note names cards and todos by id.
const WHY: &str = "The secretary withdrew this triage card as not needed.";

/// A triage card the secretary withdrew as not needed, and when; one it withdrew for a later
/// card is no undo question, since that card asks the same.
fn withdrawn_by_the_secretary(object: &Object) -> Option<(&Changeset, Datetime)> {
    let answer = object.reading.shown()?;
    if let (
        Proposer::Triage,
        Proposal::Changes(changeset),
        Responded::Withdrawn(Withdrawal::NoLongerNeeded { .. }),
    ) = (
        &object.asked.proposer,
        &object.asked.proposal,
        &answer.response,
    ) {
        return Some((changeset, answer.at));
    }
    None
}

/// File in `conversation` a restore card per triage card the secretary withdrew in the day
/// before `now` whose changes `shown` draws as rows, once each, and say how many.
pub fn offer_withdrawn(
    conversations: suzatary_lines::secretary::conversations::Conversations<'_>,
    inbox: &dyn Prodrome<InboxEvent>,
    shown: &dyn Fn(&Changeset) -> Shown,
    conversation: &ConversationId,
    now: Datetime,
) -> Result<usize, Refusal> {
    let fold = inbox::fold(inbox)?;
    let since = prodrome_data::instant::instant_of(now) - chrono::Duration::seconds(DAY_SECONDS);
    let mut filed = 0;
    for object in fold.objects() {
        let Some((changeset, at)) = withdrawn_by_the_secretary(object) else {
            continue;
        };
        let restore = Proposal::Act(Act::Restore {
            card: object.asked.asked.clone(),
        });
        let offered = fold.objects().any(|other| other.asked.proposal == restore);
        if prodrome_data::instant::instant_of(at) < since
            || offered
            || !matches!(shown(changeset), Shown::Rows(_))
        {
            continue;
        }
        let reasons = Reasons::new(WHY, object.asked.reasons.sources().to_vec())
            .map_err(|failed| Refusal::internal(failed.to_string()))?
            .citing(Reference::Proposal(object.asked.asked.clone()));
        filed::file(
            conversations,
            inbox,
            &[],
            now,
            Filing {
                conversation,
                proposer: Proposer::Secretary,
                proposal: restore,
                reasons,
                serves: match &object.asked.price {
                    Price::Serves(todo) => Some(todo.clone()),
                    Price::Own(_) => None,
                },
                revises: None,
            },
        )?;
        filed += 1;
    }
    Ok(filed)
}

/// The changes an [`Act::Restore`] naming `card` applies, while `card` is a triage card the
/// secretary withdrew as not needed.
#[must_use]
pub fn withdrawn<'f>(fold: &'f Fold, card: &ProposalRef) -> Option<&'f Changeset> {
    fold.objects()
        .find(|object| object.asked.asked == *card)
        .and_then(withdrawn_by_the_secretary)
        .map(|(changeset, _)| changeset)
}
