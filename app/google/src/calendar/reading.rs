//! The store read: each occurrence's content, and the days a reader asks for.

use std::collections::BTreeMap;

use chrono::{NaiveDate, NaiveDateTime};
use prodrome_declared::Declared;

use super::{Content, Occurrence, OccurrenceId, When};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Calendar {
    /// Each occurrence's candidates, least object name first; one is a value, more a conflict.
    occurrences: BTreeMap<OccurrenceId, Vec<Content>>,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: OccurrenceId,
    /// What it says: the least-named candidate when there are several.
    pub content: Content,
    /// Its start and end in the reader's clock, `None` all day.
    pub local: Option<(NaiveDateTime, NaiveDateTime)>,
    /// Whether two syncs disagree about it and this is one of their readings.
    pub conflicted: bool,
}

impl Entry {
    /// `09:00–09:30`, or `all day`.
    #[must_use]
    pub fn time(&self) -> String {
        match self.local {
            None => "all day".to_owned(),
            Some((start, end)) if start == end => start.format("%H:%M").to_string(),
            Some((start, end)) => format!("{}–{}", start.format("%H:%M"), end.format("%H:%M")),
        }
    }

    /// The calendar's name: the provider's, once a sync has stored it, else the account's label.
    #[must_use]
    pub fn calendar(&self) -> &str {
        match self.content.calendar_name() {
            "" => self.id.calendar().label(),
            named => named,
        }
    }
}

impl Calendar {
    /// Every writer believed, since the store has one writer and no trust to apply; a write that
    /// does not read as an occurrence is counted, never shown.
    #[must_use]
    pub fn of(events: &[Declared]) -> Self {
        let mut read = Self::default();
        for event in events {
            match Occurrence::of(event) {
                Ok(Occurrence { id, content }) => {
                    let candidates = read.occurrences.entry(id).or_default();
                    if !candidates.contains(&content) {
                        candidates.push(content);
                    }
                }
                Err(_) => read.unread += 1,
            }
        }
        read
    }

    /// Adds the reading of another plugin's store, once each: `unread` is summed, and the
    /// candidates of an id both hold keep their order.
    pub fn append(&mut self, other: Calendar) {
        for (id, candidates) in other.occurrences {
            let held = self.occurrences.entry(id).or_default();
            for content in candidates {
                if !held.contains(&content) {
                    held.push(content);
                }
            }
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

    /// The id of every occurrence held.
    pub fn ids(&self) -> impl Iterator<Item = &OccurrenceId> {
        self.occurrences.keys()
    }

    /// An occurrence's candidates: one is its content, more a conflict, none unknown.
    #[must_use]
    pub fn candidates(&self, id: &OccurrenceId) -> &[Content] {
        self.occurrences.get(id).map_or(&[], Vec::as_slice)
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
        let mut by_day: BTreeMap<NaiveDate, Vec<Entry>> = first
            .iter_days()
            .take(count as usize)
            .map(|date| (date, Vec::new()))
            .collect();
        for (id, candidates) in &self.occurrences {
            let content = &candidates[0];
            let local = match content.when() {
                When::Timed { start, end } => Some((to_local(*start), to_local(*end))),
                When::AllDay { .. } => None,
            };
            for date in content.when().days(to_local) {
                if let Some(entries) = by_day.get_mut(&date) {
                    entries.push(Entry {
                        id: id.clone(),
                        content: content.clone(),
                        local,
                        conflicted: candidates.len() > 1,
                    });
                }
            }
        }
        by_day
            .into_iter()
            .map(|(date, mut entries)| {
                entries.sort_by(|a, b| {
                    (a.local.map(|(start, _)| start), a.content.title(), &a.id).cmp(&(
                        b.local.map(|(start, _)| start),
                        b.content.title(),
                        &b.id,
                    ))
                });
                Day { date, entries }
            })
            .collect()
    }
}
