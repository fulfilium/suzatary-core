//! A calendar card whose event has ended closes as no longer needed.

use prodrome_data::instant::Instant;
use suzatary_google::calendar::When;
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::calendar_insert::CalendarInsert;
use suzatary_inbox::secretary::inbox::Object;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_inbox::secretary::responded::Withdrawal;

use crate::secretary::done_elsewhere::{Records, Seen};

/// An all-day event ends when the owner's day after its last begins, in the records' zone.
pub(crate) fn seen(card: &Object, records: &Records<'_>, now: Instant) -> Seen {
    let Proposal::Act(Act::CalendarEvent(CalendarInsert { event, .. })) = &card.asked.proposal
    else {
        return Seen::Waits;
    };
    let ended = match event.when {
        When::Timed { end, .. } => end,
        When::AllDay { end, .. } => records.zone.start(end),
    };
    if ended > now {
        return Seen::Waits;
    }
    Seen::Closed(Withdrawal::NoLongerNeeded {
        why: format!(
            "the event ended at {} UTC, so there is nothing to add",
            suzatary_base::day::instant_text(ended)
        ),
    })
}
