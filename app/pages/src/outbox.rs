use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::held::{Held, Standing, Store};
use crate::onscreen::Wake;
use crate::places::Place;
use crate::settings::Section;

/// How long an act may be on its way before the shell says so.
const LATE_MS: i64 = 5000;

/// What an act held for the connection says of its wait; a question's turn ends on these words.
pub(crate) const GOES_WHEN_BACK: &str = "It goes through once the connection is back.";

/// When each write on its way was first seen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "UnsentOutbox")]
pub(crate) struct Outbox {
    #[ts(type = "Record<string, number>")]
    since: BTreeMap<String, i64>,
}

/// One held write, in words, with where to open it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "OutboxEntry")]
pub(crate) struct Entry {
    words: String,
    href: String,
}

/// The one standing mark of the shell: none while nothing is held.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "OutboxMark")]
pub(crate) enum Mark {
    Clear,
    Held { said: String, entries: Vec<Entry> },
}

/// The new state, what the mark says, and when to step again.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(rename = "OutboxStepped")]
pub(crate) struct Stepped {
    outbox: Outbox,
    mark: Mark,
    next: Wake,
    /// The writes on their way for `LATE_MS` or more, by name: a question's turn reads the same set.
    late: Vec<String>,
}

/// What the shell hands in: the state, the held writes of every replica and the clock.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(rename = "OutboxAsk")]
pub(crate) struct Asked {
    outbox: Outbox,
    held: Vec<Held>,
    #[ts(type = "number")]
    now: i64,
}

pub(crate) fn step(Asked { outbox, held, now }: Asked) -> Stepped {
    outbox.step(&held, now)
}

fn noun(store: &Store) -> String {
    match store {
        Store::Chain { todo } => format!("A change to “{todo}”"),
        Store::Inbox => "Your answer to a card".to_owned(),
        Store::Lines => "A line you wrote".to_owned(),
        Store::Asks => "A request to the box".to_owned(),
        Store::Topics => "A new topic".to_owned(),
        Store::TopicAliases => "A topic's new name".to_owned(),
    }
}

impl Held {
    /// A refused act of a todo chain is said, with its way out, by the left-out panel: the mark
    /// does not say it twice.
    fn marked(&self) -> bool {
        !matches!(
            (&self.store, &self.standing),
            (Store::Chain { .. }, Standing::Refused { .. })
        )
    }

    fn entry(&self) -> Entry {
        let (state, place) = match &self.standing {
            Standing::Sending => ("waiting for the box.".to_owned(), self.place()),
            Standing::AwaitingTrust => (
                "waits until this device is trusted, in Settings.".to_owned(),
                Place::Settings(Section::Device),
            ),
            Standing::Refused { why } => (
                format!("the box refused it: {}.", why.trim_end_matches('.')),
                self.place(),
            ),
            Standing::Unmade { why } => (
                format!(
                    "this phone could not write it ({why}). It is kept here and goes by itself when it can."
                ),
                self.place(),
            ),
        };
        Entry {
            words: format!("{}: {state}", noun(&self.store)),
            href: place.href(),
        }
    }

    /// The page where the person made it.
    fn place(&self) -> Place<'_> {
        match &self.store {
            Store::Chain { todo } => Place::Todo(todo),
            Store::Inbox => Place::Inbox(""),
            Store::Asks => Place::Settings(Section::Top),
            Store::Lines | Store::Topics | Store::TopicAliases => Place::Conversations,
        }
    }
}

/// A write still on its way or kept for trust is not sent yet; a refused one never will be.
fn said(shown: &[&Held]) -> String {
    let refused = shown
        .iter()
        .filter(|h| matches!(h.standing, Standing::Refused { .. }))
        .count();
    let waiting = shown.len() - refused;
    [(waiting, "not sent yet"), (refused, "refused")]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, what)| format!("{n} {what}"))
        .collect::<Vec<_>>()
        .join(", ")
}

impl Outbox {
    /// A write on its way is marked only once it is late; one kept for trust, or refused, at once.
    /// What the box takes meanwhile is forgotten.
    fn step(&self, held: &[Held], now: i64) -> Stepped {
        let since: BTreeMap<String, i64> = held
            .iter()
            .filter(|h| h.standing == Standing::Sending)
            .map(|h| {
                (
                    h.name.clone(),
                    self.since.get(&h.name).copied().unwrap_or(now),
                )
            })
            .collect();
        let late_by = |h: &Held| since.get(&h.name).is_some_and(|at| now - at >= LATE_MS);
        let shown: Vec<&Held> = held
            .iter()
            .filter(|h| h.marked() && (h.standing != Standing::Sending || late_by(h)))
            .collect();
        let late = shown
            .iter()
            .filter(|h| h.standing == Standing::Sending)
            .map(|h| h.name.clone())
            .collect();
        let next = since
            .values()
            .filter(|at| now - **at < LATE_MS)
            .map(|at| at + LATE_MS)
            .min()
            .map_or(Wake::Never, |ms| Wake::At { ms, exact: true });
        let mark = if shown.is_empty() {
            Mark::Clear
        } else {
            Mark::Held {
                said: said(&shown),
                entries: shown.iter().map(|h| h.entry()).collect(),
            }
        };
        Stepped {
            outbox: Outbox { since },
            mark,
            next,
            late,
        }
    }
}
