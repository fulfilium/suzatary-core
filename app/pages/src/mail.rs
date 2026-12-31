//! Mail by date or any notmuch query, and the owner's watches on mail. Triage's reading is a
//! word on its row, never a filter, so what it dismissed stays visible. Every string from mail is text.

use components::{Chosen, Go, button, button_unavailable, choice};
use prodrome_json::FromJson;
use prosopon::ToastKind;
use suzatary_api::wire::InboxPayload;
use suzatary_base::capability::Datetime;
use suzatary_mail::mail::{Disposed, MailRow};
use suzatary_triage::wire::triage::{MailWatch, WatchOn, WatchesPayload};
use ts_rs::TS;
use viewtree::kit::Reading;
use viewtree::{Node, Program, view};

use crate::chrome::{self, Chrome, Masthead, Shape, para, told};
use crate::form;
use std::convert::Infallible;

use crate::listed::{Fact, Line, Press, listed};
use crate::mailrow::{arrived, badge, held, remembered, sender, subject};
use crate::pending::{Asks, Heard, Pending};
use crate::places::{PAGE, Place, Question};
use crate::runtime::{self, Context, Effect, Gate, Input, Kept, Listening, Local};
use crate::zone::when;
use prosopon::{Held, Slot, answered, hold, read, watch};

#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "MailFlags")]
pub struct Flags {
    pub context: Context,
    /// `""` for the inbox.
    pub query: String,
    /// `""` for every account.
    pub account: String,
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Ord, Eq)]
pub enum Hold {
    First,
    Watches,
    Asks,
}

viewtree::kinded!(Hold: First, Watches, Asks);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    /// After the row `after` keys, which must still be the last when the answer lands.
    More {
        after: String,
    },
    Cancel {
        id: String,
    },
    Reread,
}

viewtree::kinded!(Ask: More, Cancel, Reread);

/// What Load more asks: the mail before the date of the last row shown.
#[derive(Debug, Clone, PartialEq, Eq)]
enum More {
    Open { before: Datetime },
    Asking { before: Datetime },
    Failed { before: Datetime, why: String },
    Ended,
}

impl More {
    /// The box lists mail without a date last and pages by date, so nothing can be asked after such
    /// a row, nor after a page that came back short.
    fn after(page: &[MailRow]) -> More {
        match page.last().and_then(|r| r.date) {
            Some(before) if page.len() >= PAGE => More::Open { before },
            Some(_) | None => More::Ended,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Model {
    flags: Flags,
    typed: String,
    /// A search answers the inbox's fields, so both read as the inbox's.
    first: Held<InboxPayload>,
    watches: Held<Vec<MailWatch>>,
    after: Vec<MailRow>,
    more: More,
    asks: Heard,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Host(Box<Input<Hold, Ask>>),
    Typed(String),
    Search,
    More,
    Cancel(String),
    Retry,
}

#[derive(Debug)]
pub enum Mail {}

fn first(f: &Flags) -> String {
    question(f, "").path()
}

fn question<'a>(f: &'a Flags, before: &'a str) -> Question<'a> {
    if f.query.is_empty() {
        Question::Inbox {
            account: &f.account,
            before,
        }
    } else {
        Question::Search {
            q: &f.query,
            account: &f.account,
            before,
        }
    }
}

fn key(r: &MailRow) -> String {
    format!("{}/{}", r.id, r.container)
}

impl Model {
    fn last(&self) -> String {
        self.shown().last().map(key).unwrap_or_default()
    }

    /// The rows already shown that follow the last of `first`, the page now read: a row that left
    /// the first page since is gone, one the new page pushed off its end stays. None follow a page
    /// whose last row was not shown.
    fn older_than(&self, first: &[MailRow]) -> Vec<MailRow> {
        let Some(last) = first.last().map(key) else {
            return Vec::new();
        };
        let rows: Vec<&MailRow> = self.shown().collect();
        rows.iter()
            .position(|r| key(r) == last)
            .map_or_else(Vec::new, |at| {
                rows[at + 1..].iter().copied().cloned().collect()
            })
    }

    fn shown(&self) -> impl Iterator<Item = &MailRow> {
        let first = match &self.first.reading {
            Reading::Val { v } => v.messages.as_slice(),
            Reading::Loading | Reading::Error { .. } => &[],
        };
        first.iter().chain(&self.after)
    }
}

impl Program for Mail {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect<Ask>;
    type Flags = Flags;
    type Slot = Slot<Hold, Ask>;
    type Sub = runtime::Sub;

    fn init(flags: Flags) -> (Model, Vec<Effect<Ask>>) {
        let model = Model {
            typed: flags.query.clone(),
            flags,
            first: Held::loading(),
            watches: Held::loading(),
            after: Vec::new(),
            more: More::Ended,
            asks: Heard::default(),
        };
        (model, Vec::new())
    }

    crate::runtime::holds_input!();

    fn subscriptions(m: &Model) -> Listening<Hold, Ask> {
        [
            hold(Hold::First, first(&m.flags)),
            hold(Hold::Watches, Question::Watches.path()),
            watch(Hold::Asks, Local::Asks),
        ]
        .into_iter()
        .collect()
    }

    fn update(m: &mut Model, msg: Msg) -> Vec<Effect<Ask>> {
        match msg {
            Msg::Host(input) => answer(m, *input),
            Msg::Typed(words) => {
                m.typed = words;
                Vec::new()
            }
            Msg::Search => vec![Effect::Go {
                href: Place::Mail {
                    query: m.typed.trim(),
                    account: &m.flags.account,
                }
                .href(),
            }],
            Msg::More => match m.more {
                More::Asking { .. } | More::Ended => Vec::new(),
                More::Open { before } | More::Failed { before, .. } => {
                    m.more = More::Asking { before };
                    vec![Effect::Get {
                        ask: Ask::More { after: m.last() },
                        path: question(&m.flags, &before.isoformat()).path(),
                    }]
                }
            },
            Msg::Cancel(id) => {
                let act = runtime::Act::CancelWatch { watch: id.clone() };
                vec![runtime::act(Ask::Cancel { id }, act)]
            }
            Msg::Retry => vec![
                Effect::Again {
                    ask: Ask::Reread,
                    path: first(&m.flags),
                },
                Effect::Again {
                    ask: Ask::Reread,
                    path: Question::Watches.path(),
                },
            ],
        }
    }

    fn view(m: &Model) -> Node<Msg> {
        let searching = !m.flags.query.is_empty();
        let legend = if searching {
            format!("notmuch query: {}", m.flags.query)
        } else {
            "The inbox by date, across every account — whatever triage made of it.".to_owned()
        };
        let current = m.typed.clone();
        let search = view! { Div "searchbox" [components::field(
            &components::Field::new("mailsearch", "Search the mail with a notmuch query", form::SEARCH, &m.typed).prompt("notmuch query — from:, subject:, date:"),
            move |heard| match heard {
                components::Heard::Typed(components::Typed(words)) => Msg::Typed(words),
                components::Heard::Enter => Msg::Search,
                components::Heard::Escape => Msg::Typed(current.clone()),
            },
        )] };
        let chrome = Chrome {
            class: "mailpage",
            title: if searching { "Mail search" } else { "Mail" }.to_owned(),
            masthead: Masthead::Page,
            width: crate::chrome::Width::Column,
            legend: None,
            now: vec![told("", legend), search],
            shape: Shape::Rows,
        };
        let both = match (&m.first.reading, &m.watches.reading) {
            (Reading::Error { e }, _) | (_, Reading::Error { e }) => {
                Reading::Error { e: e.clone() }
            }
            (Reading::Loading, _) | (_, Reading::Loading) => Reading::Loading,
            (Reading::Val { v }, Reading::Val { v: ws }) => Reading::Val {
                v: (v, ws.as_slice()),
            },
        };
        let behind = m.first.behind.as_ref().or(m.watches.behind.as_ref());
        let status = chrome::status(&both, behind, &m.flags.context.offsets, Msg::Retry);
        let body = match &both {
            Reading::Val { v: (first, ws) } => listing(m, first, ws),
            Reading::Loading | Reading::Error { .. } => Vec::new(),
        };
        chrome::page(chrome, status, body)
    }
}

fn answer(m: &mut Model, input: Input<Hold, Ask>) -> Vec<Effect<Ask>> {
    let mut keeps = Vec::new();
    match input {
        Input::Context(c) => m.flags.context = c,
        Input::Held {
            ask: Hold::First,
            reading,
            behind,
            ..
        } => {
            let first = Held::<InboxPayload>::of(reading, behind);
            if let Reading::Val { v } = &first.reading {
                let was = m.last();
                m.after = m.older_than(&v.messages);
                // What was asked after the last row, or refused, stands while that row is the last.
                if m.after.is_empty() && v.messages.last().map(key).unwrap_or_default() != was {
                    m.more = More::after(&v.messages);
                }
                keeps = kept(&v.messages);
            }
            m.first = first;
        }
        Input::Held {
            ask: Hold::Watches,
            reading,
            behind,
            ..
        } => {
            m.watches = Held {
                reading: read::<WatchesPayload>(reading).map(|p| p.watches),
                behind,
            };
        }
        Input::Moved { .. }
        | Input::Kept { .. }
        | Input::Answered {
            ask: Ask::Reread, ..
        } => {}
        Input::Answered {
            ask: Ask::More { after },
            ..
        } if after != m.last() => {}
        Input::Answered {
            ask: Ask::More { .. },
            answer,
        } => match answered::<InboxPayload>(answer) {
            Ok(page) => {
                m.more = More::after(&page.messages);
                keeps = kept(&page.messages);
                m.after.extend(page.messages);
                if let Reading::Val { v } = &mut m.first.reading {
                    v.accounts = page.accounts;
                }
            }
            Err(why) => {
                if let More::Asking { before } = m.more {
                    m.more = More::Failed { before, why };
                }
            }
        },
        Input::Held {
            ask: Hold::Asks,
            reading,
            ..
        } => {
            if let Reading::Val { v } = read::<Asks>(reading) {
                // A watch the box has closed since this page saw it waiting leaves the list it read.
                if !m.asks.hear(v).is_empty() {
                    keeps.push(Effect::Again {
                        ask: Ask::Reread,
                        path: Question::Watches.path(),
                    });
                }
            }
        }
        Input::Answered {
            ask: Ask::Cancel { .. },
            answer,
        } => {
            return match answered::<Kept>(answer) {
                Ok(Kept {}) => Vec::new(),
                Err(words) => vec![Effect::Toast {
                    words,
                    kind: ToastKind::Error,
                }],
            };
        }
    }
    keeps
}

/// The subjects of the rows this page has read, kept for every page that names a message.
fn kept(rows: &[MailRow]) -> Vec<Effect<Ask>> {
    rows.iter()
        .filter_map(remembered)
        .map(|(r, words)| crate::named::keep_subject(&r, &words))
        .collect()
}

fn what(w: &MailWatch) -> String {
    match w.on {
        WatchOn::Sender => format!("mail from “{}”", w.text),
        WatchOn::Subject => format!("a subject with “{}”", w.text),
    }
}

fn watch_line(m: &Model, w: &MailWatch) -> Line<String> {
    let asked = runtime::Act::CancelWatch {
        watch: w.id.clone(),
    };
    let writes = matches!(m.flags.context.gate, Gate::Writes);
    let standing = writes.then(|| m.asks.standing(&asked)).flatten();
    let until = || format!("until {}", when(&m.flags.context.offsets, &w.until));
    let (label, act) = ("Cancel", w.id.clone());
    // One line of facts in every state, so that the row keeps its height.
    let (fact, press) = match standing {
        None => (until(), Press::Without),
        Some(Pending::Quiet) => (until(), Press::Sends { label, act }),
        Some(Pending::Waiting) => ("Cancelling…".to_owned(), Press::Spent { label }),
        Some(Pending::Refused { e }) => (
            until(),
            Press::Refused {
                label,
                act,
                words: e,
            },
        ),
    };
    let facts = vec![Fact::Words(fact)];
    Line {
        title: format!("Watching for {}", what(w)),
        facts,
        opens: None,
        press,
    }
}

fn line(m: &Model, r: &MailRow) -> Line<Infallible> {
    let own = |words: &str| Some(words.to_owned());
    let facts = [
        sender(r),
        arrived(&m.flags.context.offsets, r),
        (!r.account.is_empty()).then(|| r.account.clone()),
        (r.container != "inbox").then(|| r.container.clone()),
        badge(&r.disposition).and_then(|(words, _)| own(words)),
        match &r.disposition {
            Disposed::Todo { todo } => own(todo.as_str()),
            Disposed::Undecided | Disposed::Noise | Disposed::Skip | Disposed::Unkeyed => None,
        },
    ];
    Line {
        title: subject(r).to_owned(),
        facts: facts
            .into_iter()
            .flatten()
            .chain(held(r))
            .map(Fact::Words)
            .collect(),
        opens: Some(Place::Message(&r.id).href()),
        press: Press::Without,
    }
}

// From the box's roster, so a filter can find what is not shown.
fn accounts(m: &Model, accounts: &[String]) -> Node<Msg> {
    let options =
        std::iter::once(("", "All")).chain(accounts.iter().map(|a| (a.as_str(), a.as_str())));
    let options = options.map(|(value, label)| (value.to_owned(), label.into()));
    let link = |value: &String| {
        Go::Link(
            Place::Mail {
                query: &m.flags.query,
                account: value,
            }
            .href(),
        )
    };
    view! { Div "facets" [choice("Account", &Chosen::Required(m.flags.account.clone()), options, link)] }
}

fn listing(m: &Model, first: &InboxPayload, watches: &[MailWatch]) -> Vec<Node<Msg>> {
    let shown: Vec<&MailRow> = m.shown().collect();
    let what = if m.flags.query.is_empty() {
        "in the inbox"
    } else {
        "matching"
    };
    let noun = suzatary_base::spelling::plural(shown.len(), "message", "messages");
    let count = view! { P "count" [
        view! { Strong [shown.len().to_string()] },
        format!(" {noun} {what}"),
        view! { Span "countnote" ["newest first, with what triage made of each"] },
    ] };
    let empty = if m.flags.query.is_empty() {
        "Nothing in the inbox for this account."
    } else {
        "No message in the local corpus matches that query."
    };
    let lines = shown.iter().map(|r| (key(r), line(m, r)));
    let list = listed(
        "maillist",
        lines.collect(),
        empty,
        |_, never| match never {},
    );
    let more = match &m.more {
        More::Ended => None,
        More::Asking { .. } => Some(button_unavailable("Load more", "Loading…")),
        More::Open { .. } | More::Failed { .. } => Some(button("Load more", Go::Act(Msg::More))),
    };
    let failed = match &m.more {
        More::Failed { why, .. } => Some(para("problem", why.as_str())),
        More::Open { .. } | More::Asking { .. } | More::Ended => None,
    };
    let foot = more
        .filter(|_| !shown.is_empty())
        .map(|more| view! { Div "mailfoot" [more, failed] });
    let watches = (!watches.is_empty()).then(|| {
        let lines = watches.iter().map(|w| (w.id.clone(), watch_line(m, w)));
        listed("watchlist", lines.collect(), "", |_, id| Msg::Cancel(id))
    });
    vec![
        watches,
        Some(accounts(m, &first.accounts)),
        Some(count),
        Some(list),
        foot,
    ]
    .into_iter()
    .flatten()
    .collect()
}
