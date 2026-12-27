use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use suzatary_todo::wire::todo::Entry as Row;
use ts_rs::TS;

use crate::held::{Held, Standing, Store};
use crate::onscreen::Wake;
use crate::places::Place;
use crate::settings::Section;
use crate::todoparts::headline;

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
    /// What the person typed, where the mark is the one place left that shows it.
    typed: Vec<String>,
    /// The decision the person may let go of, where this is one the device keeps and has not sent.
    let_go: Option<String>,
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

/// What the shell hands in: the state, the held writes of every replica, the rows the tab shows of
/// the todos they name, the chain of those rows, and the clock.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(rename = "OutboxAsk")]
pub(crate) struct Asked {
    outbox: Outbox,
    held: Vec<Held>,
    chain: String,
    rows: Vec<Row>,
    #[ts(type = "number")]
    now: i64,
}

pub(crate) fn step(
    Asked {
        outbox,
        held,
        chain,
        rows,
        now,
    }: Asked,
) -> Stepped {
    let titles = Titles {
        chain: &chain,
        rows: &rows,
    };
    outbox.step(&held, titles, now)
}

/// The rows the tab shows, of one chain.
#[derive(Clone, Copy)]
struct Titles<'a> {
    chain: &'a str,
    rows: &'a [Row],
}

impl Titles<'_> {
    /// The title of a todo the tab shows; the id of any other.
    fn of(self, chain: &str, todo: &str) -> String {
        self.rows
            .iter()
            .find(|row| self.chain == chain && row.todo == todo)
            .map_or_else(|| todo.to_owned(), headline)
    }
}

fn noun(store: &Store, titles: Titles<'_>) -> String {
    match store {
        Store::Chain { chain, todo } => format!("A change to “{}”", titles.of(chain, todo)),
        Store::NewTodo { body } => format!("A new todo “{body}”"),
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

    fn entry(&self, titles: Titles<'_>) -> Entry {
        let (state, place) = match &self.standing {
            Standing::Sending | Standing::Kept {} => {
                ("waiting for the box.".to_owned(), self.place())
            }
            Standing::AwaitingTrust => (
                "waits until this device is trusted, in Settings.".to_owned(),
                Place::Settings(Section::Device),
            ),
            Standing::Refused { why } => (
                format!("the box refused it: {}.", why.trim_end_matches('.')),
                self.place(),
            ),
            Standing::AwaitingCopy {} => (
                "waits for the first copy from the box.".to_owned(),
                self.place(),
            ),
            Standing::Unwritable { why, .. } => (
                format!(
                    "this device could not write it: {}.",
                    why.trim_end_matches('.')
                ),
                self.place(),
            ),
            Standing::Unmade {} => (
                "this phone could not write it. It is kept here and goes by itself when it can."
                    .to_owned(),
                self.place(),
            ),
        };
        Entry {
            words: format!("{}: {state}", noun(&self.store, titles)),
            href: place.href(),
            typed: match &self.standing {
                Standing::Unwritable { typed, .. } => typed.clone(),
                Standing::Sending
                | Standing::AwaitingTrust
                | Standing::Refused { .. }
                | Standing::Kept {}
                | Standing::AwaitingCopy {}
                | Standing::Unmade {} => Vec::new(),
            },
            let_go: self.lets_go().then(|| self.name.clone()),
        }
    }

    /// The device alone holds it, so the person may let it go.
    fn lets_go(&self) -> bool {
        matches!(
            self.standing,
            Standing::Kept {}
                | Standing::AwaitingCopy {}
                | Standing::Unmade {}
                | Standing::Unwritable { .. }
        )
    }

    /// On its way to the box, and so marked only once it is late.
    fn on_its_way(&self) -> bool {
        matches!(
            self.standing,
            Standing::Sending | Standing::Kept {} | Standing::AwaitingCopy {}
        )
    }

    /// The page where the person made it.
    fn place(&self) -> Place<'_> {
        match &self.store {
            Store::Chain { todo, .. } => Place::Todo(todo),
            Store::NewTodo { .. } => Place::Todos,
            Store::Inbox => Place::Inbox(""),
            Store::Asks => Place::Settings(Section::Top),
            Store::Lines | Store::Topics | Store::TopicAliases => Place::Conversations,
        }
    }
}

/// How many of `shown` go by themselves, how many the device could not write, and how many the box
/// refused.
fn said(shown: &[&Held]) -> String {
    let (mut going, mut unwritten, mut refused) = (0, 0, 0);
    for held in shown {
        *match held.standing {
            Standing::Sending
            | Standing::AwaitingTrust
            | Standing::Kept {}
            | Standing::AwaitingCopy {}
            | Standing::Unmade {} => &mut going,
            Standing::Unwritable { .. } => &mut unwritten,
            Standing::Refused { .. } => &mut refused,
        } += 1;
    }
    [
        (going, "not sent yet"),
        (unwritten, "could not be written"),
        (refused, "refused"),
    ]
    .into_iter()
    .filter(|(n, _)| *n > 0)
    .map(|(n, what)| format!("{n} {what}"))
    .collect::<Vec<_>>()
    .join(", ")
}

impl Outbox {
    /// A write on its way is marked only once it is late; one kept for trust, or refused, at once.
    /// What the box takes meanwhile is forgotten.
    fn step(&self, held: &[Held], titles: Titles<'_>, now: i64) -> Stepped {
        let since: BTreeMap<String, i64> = held
            .iter()
            .filter(|h| h.on_its_way())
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
            .filter(|h| h.marked() && (!h.on_its_way() || late_by(h)))
            .collect();
        let late = shown
            .iter()
            .filter(|h| h.on_its_way())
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
                entries: shown.iter().map(|h| h.entry(titles)).collect(),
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
