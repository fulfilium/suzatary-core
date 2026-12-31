//! The store read: each occurrence's content, and the days a reader asks for.

use std::collections::btree_map::Entry as Slot;
use std::collections::{BTreeMap, BTreeSet};

use chrono::{NaiveDate, NaiveDateTime};
use prodrome_declared::Declared;

use super::{Attendees, CalendarName, Content, Occurrence, OccurrenceId, Status, When};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Calendar {
    /// What each occurrence's copy says: more than one where two syncs disagree.
    occurrences: BTreeMap<OccurrenceId, BTreeSet<Content>>,
    /// Writes that did not read as an occurrence.
    unread: usize,
}

/// One day of the calendar, in a reader's clock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Day {
    pub date: NaiveDate,
    /// What it holds: all-day occurrences first, then by start.
    pub entries: Vec<Entry>,
}

/// One thing as a person reads it: the copies, from any calendar, that show the same time,
/// title, place and status. An untitled one is joined with its own copies alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    first: (OccurrenceId, Content),
    rest: Vec<(OccurrenceId, Content)>,
    /// Its start and end in the reader's clock, `None` all day.
    pub local: Option<(NaiveDateTime, NaiveDateTime)>,
    /// Whether a calendar has something else for an occurrence on this line.
    pub disagrees: bool,
}

impl Entry {
    /// The line of one copy, shown all day.
    #[must_use]
    pub fn alone(id: OccurrenceId, content: Content) -> Self {
        Self {
            first: (id, content),
            rest: Vec::new(),
            local: None,
            disagrees: false,
        }
    }

    /// Every copy the line joins, at least one.
    pub fn copies(&self) -> impl Iterator<Item = &(OccurrenceId, Content)> {
        std::iter::once(&self.first).chain(&self.rest)
    }

    #[must_use]
    pub fn when(&self) -> &When {
        self.first.1.when()
    }

    #[must_use]
    pub fn title(&self) -> &str {
        self.first.1.title()
    }

    #[must_use]
    pub fn place(&self) -> &str {
        self.first.1.place()
    }

    #[must_use]
    pub fn status(&self) -> Status {
        self.first.1.status()
    }

    /// `09:00–09:30`, or `all day`.
    #[must_use]
    pub fn time(&self) -> String {
        match self.local {
            None => "all day".to_owned(),
            Some((start, end)) if start == end => start.format("%H:%M").to_string(),
            Some((start, end)) => format!("{}–{}", start.format("%H:%M"), end.format("%H:%M")),
        }
    }

    /// The name of each calendar that carries it: the provider's, once a sync has stored it,
    /// else the account's label, which also tells apart two that the provider names alike.
    #[must_use]
    pub fn calendars(&self) -> BTreeSet<String> {
        let mut named: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for (id, content) in self.copies() {
            let label = id.calendar().label();
            let name = match content.calendar_name() {
                "" => label,
                name => name,
            };
            named.entry(name).or_default().insert(label);
        }
        named
            .into_iter()
            .flat_map(|(name, labels)| {
                let alike = labels.len() > 1;
                labels.into_iter().map(move |label| {
                    if alike {
                        format!("{name} ({label})")
                    } else {
                        name.to_owned()
                    }
                })
            })
            .collect()
    }

    /// How many events the line joins: for each `UID`, the most instances one calendar has on it.
    /// Above one, they are alike and may not be one thing.
    #[must_use]
    pub fn events(&self) -> usize {
        let mut held: BTreeMap<&str, BTreeMap<&CalendarName, BTreeSet<&str>>> = BTreeMap::new();
        for (id, _) in self.copies() {
            held.entry(id.uid())
                .or_default()
                .entry(id.calendar())
                .or_default()
                .insert(id.occurrence());
        }
        held.values()
            .filter_map(|calendars| calendars.values().map(BTreeSet::len).max())
            .sum()
    }

    /// Everyone any copy names, and as many more as the fullest copy counts beyond them.
    #[must_use]
    pub fn attendees(&self) -> Attendees {
        let mut named: Vec<&str> = Vec::new();
        let mut people = 0;
        for (_, content) in self.copies() {
            let attendees = content.attendees();
            let count = u32::try_from(attendees.named().len()).unwrap_or(u32::MAX);
            people = people.max(count.saturating_add(attendees.unnamed()));
            for name in attendees.named() {
                if !named.contains(&name.as_str()) {
                    named.push(name.as_str());
                }
            }
        }
        let count = u32::try_from(named.len()).unwrap_or(u32::MAX);
        Attendees::of(named, people.saturating_sub(count))
    }
}

/// What a line shows, which its copies agree on; `alone` keeps an untitled occurrence from
/// matching any other.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Shown<'a> {
    when: &'a When,
    title: &'a str,
    place: &'a str,
    status: Status,
    alone: Option<(&'a str, &'a str)>,
}

impl<'a> Shown<'a> {
    fn of(id: &'a OccurrenceId, content: &'a Content) -> Self {
        Self {
            when: content.when(),
            title: content.title(),
            place: content.place(),
            status: content.status(),
            alone: content
                .title()
                .is_empty()
                .then(|| (id.uid(), id.occurrence())),
        }
    }
}

/// One copy, borrowed.
type CopyRef<'a> = (&'a OccurrenceId, &'a Content);

/// How a store's copies fall into lines: numbers alone, so it can be shown from a live store.
#[derive(Debug, Default)]
pub struct Likeness {
    pub copies: usize,
    pub lines: usize,
    /// Occurrences, by `UID` and original start, that two or more calendars carry.
    pub occurrences_in_two_calendars: usize,
    /// Lines on which one calendar has events with different `UID`s.
    pub lines_of_two_events_in_one_calendar: usize,
    /// Lines that join events with different `UID`s from two or more calendars.
    pub lines_of_two_events_across_calendars: usize,
    /// Events of one calendar with an instance keyed by a date and another by a time.
    pub events_keyed_by_a_date_and_a_time: usize,
    pub occurrences_that_disagree: usize,
    /// Times and titles that still make more than one line.
    pub times_and_titles_on_two_lines: usize,
    /// Of those, the ones with a cancelled line beside a standing one.
    pub cancelled_beside_standing: usize,
}

impl Calendar {
    /// Each line's copies, the first apart: a line has at least one.
    fn lines(&self) -> BTreeMap<Shown<'_>, (CopyRef<'_>, Vec<CopyRef<'_>>)> {
        let mut lines = BTreeMap::new();
        for (id, content) in self.copies() {
            match lines.entry(Shown::of(id, content)) {
                Slot::Vacant(slot) => {
                    slot.insert(((id, content), Vec::new()));
                }
                Slot::Occupied(mut slot) => slot.get_mut().1.push((id, content)),
            }
        }
        lines
    }

    #[must_use]
    pub fn likeness(&self) -> Likeness {
        let mut read = Likeness {
            copies: self.copies().count(),
            occurrences_that_disagree: self
                .disputed()
                .iter()
                .map(|id| (id.uid(), id.occurrence()))
                .collect::<BTreeSet<_>>()
                .len(),
            ..Likeness::default()
        };
        let mut carriers: BTreeMap<(&str, &str), BTreeSet<&CalendarName>> = BTreeMap::new();
        for id in self.ids() {
            carriers
                .entry((id.uid(), id.occurrence()))
                .or_default()
                .insert(id.calendar());
        }
        read.occurrences_in_two_calendars = carriers.values().filter(|c| c.len() > 1).count();
        let mut forms: BTreeMap<(&CalendarName, &str), BTreeSet<bool>> = BTreeMap::new();
        for id in self.ids() {
            forms
                .entry((id.calendar(), id.uid()))
                .or_default()
                .insert(id.occurrence().contains('T'));
        }
        read.events_keyed_by_a_date_and_a_time = forms.values().filter(|f| f.len() > 1).count();
        let mut titled: BTreeMap<(&When, &str), Vec<Status>> = BTreeMap::new();
        for (shown, (first, rest)) in self.lines() {
            read.lines += 1;
            if !shown.title.is_empty() {
                let lines = titled.entry((shown.when, shown.title)).or_default();
                lines.push(shown.status);
            }
            let ids = std::iter::once(first).chain(rest).map(|(id, _)| id);
            let uids: BTreeSet<&str> = ids.clone().map(OccurrenceId::uid).collect();
            let calendars: BTreeSet<&CalendarName> =
                ids.clone().map(OccurrenceId::calendar).collect();
            let within: BTreeSet<(&CalendarName, &str)> =
                ids.map(|id| (id.calendar(), id.uid())).collect();
            if within.len() > calendars.len() {
                read.lines_of_two_events_in_one_calendar += 1;
            }
            if uids.len() > 1 && calendars.len() > 1 {
                read.lines_of_two_events_across_calendars += 1;
            }
        }
        for statuses in titled.values().filter(|statuses| statuses.len() > 1) {
            read.times_and_titles_on_two_lines += 1;
            let cancelled = statuses.iter().filter(|s| **s == Status::Cancelled).count();
            if cancelled > 0 && cancelled < statuses.len() {
                read.cancelled_beside_standing += 1;
            }
        }
        read
    }

    /// Every writer believed, since the store has one writer and no trust to apply; a write that
    /// does not read as an occurrence is counted, never shown.
    #[must_use]
    pub fn of(events: &[Declared]) -> Self {
        let mut read = Self::default();
        for event in events {
            match Occurrence::of(event) {
                Ok(Occurrence { id, content }) => {
                    read.occurrences.entry(id).or_default().insert(content);
                }
                Err(_) => read.unread += 1,
            }
        }
        read
    }

    /// Adds another plugin's store, once: `unread` is summed.
    pub fn append(&mut self, other: Calendar) {
        for (id, candidates) in other.occurrences {
            self.occurrences.entry(id).or_default().extend(candidates);
        }
        self.unread += other.unread;
    }

    /// How many writes did not read as an occurrence: a plugin's item whose span, calendar or
    /// field its schema admitted and this reader does not.
    #[must_use]
    pub fn unread(&self) -> usize {
        self.unread
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.occurrences.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.occurrences.is_empty()
    }

    /// Every copy held: what one calendar says of one occurrence.
    pub fn copies(&self) -> impl Iterator<Item = (&OccurrenceId, &Content)> {
        self.occurrences
            .iter()
            .flat_map(|(id, contents)| contents.iter().map(move |content| (id, content)))
    }

    /// The id of every occurrence held.
    pub fn ids(&self) -> impl Iterator<Item = &OccurrenceId> {
        self.occurrences.keys()
    }

    /// The occurrences whose copies disagree: they show different things, or two calendars each
    /// have one standing instance of their event, at different original starts, and show it
    /// differently, as when one moved a one-off.
    fn disputed(&self) -> BTreeSet<&OccurrenceId> {
        type Starts<'a> = BTreeMap<&'a str, BTreeSet<Shown<'a>>>;
        let mut readings: BTreeMap<(&str, &str), BTreeSet<Shown>> = BTreeMap::new();
        let mut standing: BTreeMap<&str, BTreeMap<&CalendarName, Starts>> = BTreeMap::new();
        for (id, content) in self.copies() {
            readings
                .entry((id.uid(), id.occurrence()))
                .or_default()
                .insert(Shown::of(id, content));
            if content.status() != Status::Cancelled {
                standing
                    .entry(id.uid())
                    .or_default()
                    .entry(id.calendar())
                    .or_default()
                    .entry(id.occurrence())
                    .or_default()
                    .insert(Shown::of(id, content));
            }
        }
        let apart = |uid| {
            let singles: Vec<(&&str, &BTreeSet<Shown>)> = standing
                .get(uid)
                .into_iter()
                .flat_map(BTreeMap::values)
                .filter(|starts| starts.len() == 1)
                .filter_map(BTreeMap::first_key_value)
                .collect();
            singles.iter().any(|(start, shown)| {
                singles
                    .iter()
                    .any(|(other, seen)| start != other && shown.is_disjoint(seen))
            })
        };
        self.ids()
            .filter(|id| {
                let differ = readings
                    .get(&(id.uid(), id.occurrence()))
                    .is_some_and(|shown| shown.len() > 1);
                differ || apart(id.uid())
            })
            .collect()
    }

    /// `count` days from `first` in a reader's clock, `to_local` placing a UTC instant there;
    /// cancelled occurrences are kept and read as cancelled.
    #[must_use]
    pub fn days(
        &self,
        first: NaiveDate,
        count: u32,
        to_local: &dyn Fn(NaiveDateTime) -> NaiveDateTime,
    ) -> Vec<Day> {
        let disputed = self.disputed();
        let mut by_day: BTreeMap<NaiveDate, Vec<Entry>> = first
            .iter_days()
            .take(count as usize)
            .map(|date| (date, Vec::new()))
            .collect();
        for (shown, (one, more)) in self.lines() {
            let local = match shown.when {
                When::Timed { start, end } => Some((to_local(*start), to_local(*end))),
                When::AllDay { .. } => None,
            };
            let held = |(id, content): CopyRef| (id.clone(), content.clone());
            let disagrees = std::iter::once(&one)
                .chain(&more)
                .any(|(id, _)| disputed.contains(id));
            let entry = Entry {
                first: held(one),
                rest: more.into_iter().map(held).collect(),
                local,
                disagrees,
            };
            for date in shown.when.days(to_local) {
                if let Some(entries) = by_day.get_mut(&date) {
                    entries.push(entry.clone());
                }
            }
        }
        by_day
            .into_iter()
            .map(|(date, mut entries)| {
                entries.sort_by(|a, b| {
                    (a.local.map(|(start, _)| start), a.title(), &a.first.0).cmp(&(
                        b.local.map(|(start, _)| start),
                        b.title(),
                        &b.first.0,
                    ))
                });
                Day { date, entries }
            })
            .collect()
    }
}
