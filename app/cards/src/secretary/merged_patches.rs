//! A repository card whose patch the default branch already holds is done another way.

use prodrome_data::instant::Instant;
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::inbox::Object;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_inbox::secretary::responded::Withdrawal;

use crate::secretary::done_elsewhere::{Records, Seen};

pub(crate) fn seen(card: &Object, records: &Records<'_>, _: Instant) -> Seen {
    let Proposal::Act(Act::Patch { repo, patch, .. }) = &card.asked.proposal else {
        return Seen::Waits;
    };
    match records.repositories.merged(repo, patch) {
        Ok(Some(held)) => Seen::Closed(Withdrawal::DoneElsewhere {
            what: format!(
                "its change is already in {repo}'s {} at {}, so nothing is left to publish",
                held.branch,
                held.tip.short()
            ),
        }),
        Ok(None) => Seen::Waits,
        Err(failure) => Seen::Unread(format!("{repo}: {failure}")),
    }
}
