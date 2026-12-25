//! Whether a calendar sink's insert reached the calendar, read back from the store the account's
//! calendar source keeps.
//!
//! The host claims a sink's object before its request leaves and never sends a claimed object
//! again, so an insert whose answer was lost is known only by reading the calendar. An occurrence
//! confirms the insert of `event` when its `UID` is `event`, or `event`, `@` and a domain, as
//! Google spells the `iCalUID` of an event inserted under the id `event`.

use chrono::{Duration, NaiveDateTime, NaiveTime};
use suzatary_base::effect_name::EffectName;

use super::{OccurrenceId, When};

/// How long after an insert a provider's listing may still not show it.
const SETTLE: Duration = Duration::minutes(10);

/// An insert the box sent: its key, its span, and when its request left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    pub event: EffectName,
    pub when: When,
    pub at: NaiveDateTime,
}

/// One read of the calendar the sink wrote to: when the source's read began, the span it listed
/// (`from` inclusive, `to` exclusive, as a provider's listing bounds it), and what the store holds.
#[derive(Debug, Clone, Copy)]
pub struct Read<'a> {
    pub began: NaiveDateTime,
    pub from: NaiveDateTime,
    pub to: NaiveDateTime,
    pub held: &'a [OccurrenceId],
}

/// What one read says of one sent insert.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub enum ReadBack {
    /// The store holds the event.
    Found(OccurrenceId),
    /// The read began before the insert could show, so its absence says nothing yet.
    Waiting,
    /// The event lies outside the span the read lists, so no read confirms it.
    Unlisted,
    /// A read that lists the event's span, begun after the insert could show, does not hold it.
    /// The claim stops a second send, so the box reports this to the owner.
    Missing,
}

/// Whether an occurrence with this `UID` is the one the insert of `event` made.
#[must_use]
pub fn confirms(event: &EffectName, uid: &str) -> bool {
    uid.strip_prefix(event.as_str())
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('@'))
}

impl Sent {
    pub fn read_back(&self, read: Read<'_>) -> ReadBack {
        if let Some(found) = read.held.iter().find(|id| confirms(&self.event, id.uid())) {
            return ReadBack::Found(found.clone());
        }
        let (start, end) = match self.when {
            When::Timed { start, end } => (start, end),
            When::AllDay { start, end } => {
                (start.and_time(NaiveTime::MIN), end.and_time(NaiveTime::MIN))
            }
        };
        if read.began < self.at + SETTLE {
            ReadBack::Waiting
        } else if end <= read.from || start >= read.to {
            ReadBack::Unlisted
        } else {
            ReadBack::Missing
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::calendar::CalendarName;

    fn instant(day: u32, hour: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, day)
            .and_then(|day| day.and_hms_opt(hour, 0, 0))
            .expect("an instant")
    }

    /// The read-back is the only witness of a claimed insert whose answer was lost: an absent
    /// event must come out `Missing`, so the box reports it, and never pass as `Waiting` or
    /// `Unlisted` once a read that lists its span has had time to see it.
    #[test]
    fn a_sent_insert_the_read_does_not_find_is_missing() {
        let event = EffectName::of_proposal("p0123456789abcdef0123456789abcdef");
        let sent = Sent {
            event: event.clone(),
            when: When::timed(instant(14, 9), instant(14, 10)).expect("a span"),
            at: instant(11, 9),
        };
        let calendar = CalendarName::parse("PLUGIN_GOOGLECALENDAR_ADA").expect("a calendar");
        let other = OccurrenceId::new(calendar.clone(), "other@example.test", "20261214T090000Z")
            .expect("an id");
        let read = |began: NaiveDateTime, held: &[OccurrenceId]| {
            let read = Read {
                began,
                from: began - Duration::days(7),
                to: began + Duration::days(90),
                held,
            };
            sent.read_back(read)
        };
        let later = instant(11, 10);
        assert_eq!(
            read(instant(11, 9), std::slice::from_ref(&other)),
            ReadBack::Waiting
        );
        assert_eq!(read(later, std::slice::from_ref(&other)), ReadBack::Missing);
        assert_eq!(read(later, &[]), ReadBack::Missing);
        let prefixed =
            OccurrenceId::new(calendar.clone(), &format!("{event}0"), "20261214T090000Z")
                .expect("an id");
        assert_eq!(
            read(later, &[prefixed]),
            ReadBack::Missing,
            "a longer id is another event"
        );
        assert_eq!(
            read(instant(22, 9), &[]),
            ReadBack::Unlisted,
            "a week past it"
        );
        for uid in [event.to_string(), format!("{event}@example.test")] {
            let found =
                OccurrenceId::new(calendar.clone(), &uid, "20261214T090000Z").expect("an id");
            assert_eq!(
                read(instant(11, 9), &[other.clone(), found.clone()]),
                ReadBack::Found(found)
            );
        }
    }
}
