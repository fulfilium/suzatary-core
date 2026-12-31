//! The calendar read over its in-memory stores: a later write supersedes, two stores join, and
//! the days join copies.

use chrono::{NaiveDate, NaiveDateTime};
use prodrome_data::event::Actor;
use prodrome_data::literal::Datetime;
use prodrome_declared::{Declaration, Declared};
use proptest::prelude::*;

use suzatary_google::calendar::{
    Attendees, Calendar, CalendarName, Content, Day, Entry, Occurrence, OccurrenceId, Status, When,
};
use suzatary_store::store::learn;
use suzatary_store::store::{Reads as _, frontier};
use suzatary_stores::stores::InMemory;

fn schema() -> Declaration {
    Declaration::admit(suzatary_google::calendar::SCHEMA).expect("lawful")
}

fn occurrence(uid: &str, key: &str, title: &str, when: &str, status: Status) -> Occurrence {
    Occurrence {
        id: OccurrenceId::new(
            CalendarName::parse("PLUGIN_ICS_HOME").expect("a name"),
            uid,
            key,
        )
        .expect("an id"),
        content: Content::new(
            title.to_owned(),
            When::parse(when).expect("a span"),
            String::new(),
            Attendees::of([], 0),
            status,
            String::new(),
        )
        .expect("content"),
    }
}

fn standup(status: Status) -> Occurrence {
    occurrence(
        "standup",
        "20261005T130000Z",
        "Standup",
        "2026-10-05T13:00:00Z/2026-10-05T13:30:00Z",
        status,
    )
}

fn learnt(store: &InMemory<Declared>, occurrences: &[Occurrence]) {
    let schema = schema();
    let at = Datetime::new(2026, 10, 5, 10, 0, 0, 0).expect("an instant");
    let ics = Actor::new("ics").expect("an actor");
    let events = occurrences
        .iter()
        .map(|occurrence| occurrence.event(&schema, at, &ics).expect("an event"))
        .collect();
    learn(store, events).expect("learns");
}

#[test]
fn a_cancellation_supersedes_and_reads_as_cancelled() {
    let store = InMemory::<Declared>::at(schema());
    learnt(&store, &[standup(Status::Confirmed)]);
    learnt(&store, &[standup(Status::Cancelled)]);
    let read = Calendar::of(&frontier(&store.nodes().expect("reads")));
    let held: Vec<Status> = read.copies().map(|(_, content)| content.status()).collect();
    assert_eq!(
        held,
        [Status::Cancelled],
        "the later write rests on the earlier"
    );
    assert_eq!(read.unread(), 0);
}

#[test]
fn two_stores_read_as_their_union() {
    let one = InMemory::<Declared>::at(schema());
    let two = InMemory::<Declared>::at(schema());
    learnt(&one, &[standup(Status::Confirmed)]);
    learnt(
        &two,
        &[occurrence(
            "retreat",
            "20261004",
            "Retreat",
            "2026-10-04/2026-10-06",
            Status::Confirmed,
        )],
    );
    let mut read = Calendar::of(&frontier(&one.nodes().expect("reads")));
    read.append(Calendar::of(&frontier(&two.nodes().expect("reads"))));
    assert_eq!(read.len(), 2);
}

/// A one-off moved in one calendar keeps both times, and each line says the copies disagree.
#[test]
fn copies_that_disagree_are_all_shown_and_say_so() {
    let at = |calendar: &str, key: u32, hour: u32, status| {
        let when = format!("2026-10-05T{hour}:00:00Z/2026-10-05T{hour}:30:00Z");
        let key = format!("20261005T{key}0000Z");
        let mut copy = occurrence("a", &key, "Call", &when, status);
        copy.id = OccurrenceId::new(CalendarName::parse(calendar).expect("a name"), "a", &key)
            .expect("an id");
        copy
    };
    let lines = |copies: &[Occurrence]| -> Vec<(bool, usize)> {
        week(&read(copies))[0]
            .entries
            .iter()
            .map(|entry| (entry.disagrees, entry.events()))
            .collect()
    };
    let (home, work) = ("PLUGIN_ICS_HOME", "PLUGIN_ICS_WORK");
    let (yes, gone) = (Status::Confirmed, Status::Cancelled);
    assert_eq!(
        [
            // A one-off each calendar first saw at another time.
            lines(&[at(home, 13, 13, yes), at(work, 15, 15, yes)]),
            // One moved after both had seen it.
            lines(&[
                at(home, 13, 13, gone),
                at(home, 15, 15, yes),
                at(work, 13, 13, yes),
            ]),
            // Two calendars holding different instances of one series.
            lines(&[
                at(home, 13, 13, yes),
                at(home, 15, 15, yes),
                at(work, 13, 13, yes),
                at(work, 15, 15, yes),
                at("PLUGIN_ICS_ADA", 17, 17, yes),
            ]),
            // One instance moved onto another.
            lines(&[at(home, 13, 15, yes), at(home, 15, 15, yes)]),
        ],
        [
            vec![(true, 1), (true, 1)],
            vec![(true, 1), (true, 1), (true, 1)],
            vec![(false, 1), (false, 1), (false, 1)],
            vec![(false, 2)],
        ]
    );
}

/// Copies drawn from few calendars, `UID`s and readings, so they often meet.
fn copy() -> impl Strategy<Value = Occurrence> {
    (
        prop::sample::select(vec!["PLUGIN_ICS_HOME", "PLUGIN_ICS_WORK", "PLUGIN_ICS_ADA"]),
        prop::sample::select(vec!["a", "b", "c"]),
        prop::sample::select(vec!["20261005T130000Z", "20261006T130000Z"]),
        prop::sample::select(vec!["", "Call", "Standup"]),
        prop::sample::select(vec![
            "2026-10-05T13:00:00Z/2026-10-05T13:30:00Z",
            "2026-10-05/2026-10-07",
        ]),
        prop::sample::select(vec![Status::Confirmed, Status::Cancelled]),
    )
        .prop_map(|(calendar, uid, key, title, when, status)| {
            let mut copy = occurrence(uid, key, title, when, status);
            copy.id = OccurrenceId::new(CalendarName::parse(calendar).expect("a name"), uid, key)
                .expect("an id");
            copy
        })
}

fn read(copies: &[Occurrence]) -> Calendar {
    let schema = schema();
    let at = Datetime::new(2026, 10, 5, 10, 0, 0, 0).expect("an instant");
    let ics = Actor::new("ics").expect("an actor");
    let events: Vec<Declared> = copies
        .iter()
        .map(|copy| copy.event(&schema, at, &ics).expect("an event"))
        .collect();
    Calendar::of(&events)
}

fn week(read: &Calendar) -> Vec<Day> {
    let first = NaiveDate::from_ymd_opt(2026, 10, 5).expect("a literal day");
    read.days(first, 3, &|utc: NaiveDateTime| utc)
}

proptest! {
    #[test]
    fn the_days_join_copies_in_any_order_and_lose_none(
        one in prop::collection::vec(copy(), 0..6),
        two in prop::collection::vec(copy(), 0..6),
    ) {
        let mut joined = read(&one);
        joined.append(read(&two));
        let mut turned = read(&two);
        turned.append(read(&one));
        prop_assert_eq!(week(&joined), week(&turned));
        let mut twice = joined.clone();
        twice.append(joined.clone());
        prop_assert_eq!(week(&joined), week(&twice));
        for day in week(&joined) {
            let held: Vec<_> = day.entries.iter().flat_map(Entry::copies).collect();
            for (place, copy) in held.iter().enumerate() {
                prop_assert!(!held[..place].contains(copy), "one copy on two lines");
            }
            for entry in &day.entries {
                for (id, content) in entry.copies() {
                    prop_assert_eq!(content.title(), entry.title());
                    prop_assert_eq!(content.when(), entry.when());
                    prop_assert_eq!(content.status(), entry.status());
                    prop_assert!(entry.calendars().contains(id.calendar().label()));
                }
            }
        }
        // Every copy drawn has a line: all of them touch the first day.
        let first = &week(&joined)[0];
        let held: Vec<_> = first.entries.iter().flat_map(Entry::copies).cloned().collect();
        for copy in one.iter().chain(&two) {
            prop_assert!(held.contains(&(copy.id.clone(), copy.content.clone())));
        }
    }
}
