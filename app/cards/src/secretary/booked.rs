//! A calendar card is done another way once the calendar holds an event with its start and title
//! that the card did not make.

use prodrome_data::instant::Instant;
use suzatary_google::calendar::{Status, When, confirms};
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::calendar_insert::CalendarInsert;
use suzatary_inbox::secretary::inbox::Object;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_inbox::secretary::responded::Withdrawal;

use crate::secretary::done_elsewhere::{Records, Seen};

pub(crate) fn seen(card: &Object, records: &Records<'_>, _: Instant) -> Seen {
    let Proposal::Act(Act::CalendarEvent(CalendarInsert { event, .. })) = &card.asked.proposal
    else {
        return Seen::Waits;
    };
    // The calendar's days are the owner's.
    let day = match event.when {
        When::Timed { start, .. } => records.zone.wall(start).date(),
        When::AllDay { start, .. } => start,
    };
    let days = match records.calendar.days(day, 1) {
        Ok(days) => days,
        Err(failed) => return Seen::Unread(format!("calendar: {failed}")),
    };
    let own = card.id.effect();
    let held = days.iter().flat_map(|day| &day.entries).any(|entry| {
        let same_start = match (&event.when, entry.content.when()) {
            (When::Timed { start, .. }, When::Timed { start: held, .. }) => start == held,
            (When::AllDay { start, .. }, When::AllDay { start: held, .. }) => start == held,
            (When::Timed { .. }, When::AllDay { .. })
            | (When::AllDay { .. }, When::Timed { .. }) => false,
        };
        let standing = match entry.content.status() {
            Status::Confirmed | Status::Tentative => true,
            Status::Cancelled => false,
        };
        same_start
            && standing
            && entry.content.title().trim() == event.title.as_str()
            && !confirms(&own, entry.id.uid())
    });
    if !held {
        return Seen::Waits;
    }
    Seen::Closed(Withdrawal::DoneElsewhere {
        what: format!(
            "the calendar already holds \"{}\" on {day}",
            event.title.as_str()
        ),
    })
}
