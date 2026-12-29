use std::collections::BTreeMap;
use std::iter;

use serde::{Deserialize, Serialize};
use suzatary_todo::wire::todo::Entry as Row;
use ts_rs::TS;

use crate::elsewhere::{Kind, Thing, Way};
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

/// The new state, what the strip says of the held writes, and when to step again.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(rename = "OutboxStepped")]
pub(crate) struct Stepped {
    outbox: Outbox,
    things: Vec<Thing>,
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
    /// A refused act of a todo chain is said, with its way out, by the copy's own row: this one
    /// does not say it twice.
    fn marked(&self) -> bool {
        !matches!(
            (&self.store, &self.standing),
            (Store::Chain { .. }, Standing::Refused { .. })
        )
    }

    fn thing(&self, titles: Titles<'_>) -> Thing {
        let here = |kind, state: &str| (kind, state.to_owned(), self.place());
        let (kind, state, place) = match &self.standing {
            Standing::Sending | Standing::Kept {} => here(Kind::NotSent, "waiting for the box."),
            Standing::AwaitingTrust => (
                Kind::NotSent,
                "waits until this device is trusted, in Settings.".to_owned(),
                Place::Settings(Section::Device),
            ),
            Standing::Refused { why } => here(
                Kind::Refused,
                &format!("the box refused it: {}.", why.trim_end_matches('.')),
            ),
            Standing::AwaitingCopy {} => {
                here(Kind::NotSent, "waits for the first copy from the box.")
            }
            Standing::Unwritable { why, .. } => here(
                Kind::Unsaved,
                &format!(
                    "this device could not write it: {}.",
                    why.trim_end_matches('.')
                ),
            ),
            Standing::Unmade {} => here(
                Kind::NotSent,
                "this phone could not write it. It is kept here and goes by itself when it can.",
            ),
        };
        let open = Way::Open { href: place.href() };
        let let_go = self.lets_go().then(|| Way::LetGo {
            held: self.name.clone(),
        });
        let noun = noun(&self.store, titles);
        Thing {
            kind,
            key: self.name.clone(),
            words: format!("{noun}: {state}"),
            about: Some(noun),
            typed: match &self.standing {
                Standing::Unwritable { typed, .. } => typed.clone(),
                Standing::Sending
                | Standing::AwaitingTrust
                | Standing::Refused { .. }
                | Standing::Kept {}
                | Standing::AwaitingCopy {}
                | Standing::Unmade {} => Vec::new(),
            },
            ways: iter::once(open).chain(let_go).collect(),
        }
    }

    /// The device alone holds it, so the person may let it go. A refused change to a todo goes with its copy, and a
    /// refused tap stands on its card until the person taps there again.
    fn lets_go(&self) -> bool {
        match &self.standing {
            Standing::Kept {}
            | Standing::AwaitingCopy {}
            | Standing::Unmade {}
            | Standing::Unwritable { .. } => true,
            Standing::Refused { .. } => self.marked() && self.store != Store::Inbox,
            Standing::Sending | Standing::AwaitingTrust => false,
        }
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
        Stepped {
            outbox: Outbox { since },
            things: shown.iter().map(|h| h.thing(titles)).collect(),
            next,
            late,
        }
    }
}
