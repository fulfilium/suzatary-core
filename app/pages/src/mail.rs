//! Mail by date or any notmuch query, and the owner's watches on mail. Triage's reading is a
//! badge, never a filter, so what it dismissed stays visible. Every string from mail is text.

use prodrome_json::FromJson;
use suzatary_api::wire::InboxPayload;
use suzatary_mail::mail::MailRow;
use suzatary_triage::wire::triage::{MailWatch, WatchOn, WatchesPayload};
use ts_rs::TS;
use viewtree::Attr::{
    AriaCurrent, AriaLabel, Class, Data, Disabled, EnterKeyHint, Hidden, Href, Placeholder, Title,
    Type, Value,
};
use viewtree::kit::{Reading, para};
use viewtree::{Node, Program, view};

use crate::card::unanswered;
use crate::chrome::{self, Chrome, Masthead, Shape, inline_wait, mark};
use crate::intents::{Intents, Shown};
use crate::mailrow::{account, arrived, decided, folder, held, remembered, sender, subject, todo};
use crate::places::{PAGE, Place, Question};
use crate::runtime::{
    self, AppEffect, Context, Effect, Gate, Input, Listening, Local, Outcome, Said, Secret, Told,
};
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
    Intents,
}

viewtree::kinded!(Hold: First, Watches, Intents);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    /// After the row `after` keys, which must still be the last when the answer lands.
    More {
        after: String,
    },
    Cancel {
        id: String,
    },
}

viewtree::kinded!(Ask: More, Cancel);

/// `Ended`: the last page came back short.
#[derive(Debug, Clone, PartialEq, Eq)]
enum More {
    Open,
    Asking,
    Failed(String),
    Ended,
}

impl More {
    fn after(n: usize) -> More {
        if n < PAGE { More::Ended } else { More::Open }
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
    intents: Intents,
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
            more: More::Open,
            intents: Intents::default(),
        };
        (model, Vec::new())
    }

    fn subscriptions(m: &Model) -> Listening<Hold, Ask> {
        [
            hold(Hold::First, first(&m.flags)),
            hold(Hold::Watches, Question::Watches.path()),
            watch(Hold::Intents, Local::Intents),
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
            Msg::More if matches!(m.more, More::Asking | More::Ended) => Vec::new(),
            Msg::More => {
                m.more = More::Asking;
                let before = m
                    .shown()
                    .last()
                    .map(|r| r.date)
                    .map_or_else(String::new, |d| {
                        d.map_or_else(String::new, suzatary_base::capability::Datetime::isoformat)
                    });
                vec![Effect::Get {
                    ask: Ask::More { after: m.last() },
                    path: question(&m.flags, &before).path(),
                }]
            }
            // A second tap of a cancel the tab already asked is one ask: the intents answer it `Already`.
            Msg::Cancel(id) => vec![Effect::Other(AppEffect::Act {
                act: runtime::Act::CancelWatch { watch: id.clone() },
                ask: Ask::Cancel { id },
                secret: Secret::None,
                told: Told::Held,
            })],
            Msg::Retry => vec![
                Effect::Again {
                    path: first(&m.flags),
                },
                Effect::Again {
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
        let search = view! { Div "searchbox" [view! { Form @submit(Msg::Search) [
            view! { Input "search" {Type => "search", Value => &m.typed, Placeholder => "notmuch query — from:, subject:, date:", AriaLabel => "search the mail with a notmuch query", EnterKeyHint => "search"} @input(Msg::Typed) },
        ] }] };
        let chrome = Chrome {
            class: "mailpage",
            title: if searching { "Mail search" } else { "Mail" }.to_owned(),
            masthead: Masthead::Page,
            width: crate::chrome::Width::Column,
            back: None,
            legend: None,
            now: vec![para("legend", legend), search],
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
        } => {
            let first = Held::<InboxPayload>::of(reading, behind);
            if let Reading::Val { v } = &first.reading {
                // The pages after were read after another first page, so they go.
                m.after.clear();
                m.more = More::after(v.messages.len());
                keeps = kept(&v.messages);
            }
            m.first = first;
        }
        Input::Held {
            ask: Hold::Watches,
            reading,
            behind,
        } => {
            m.watches = Held {
                reading: read::<WatchesPayload>(reading).map(|p| p.watches),
                behind,
            };
        }
        Input::Heard { ask, .. } | Input::Opened { ask } | Input::Lost { ask } => match ask {},
        Input::Answered {
            ask: Ask::More { after },
            ..
        } if after != m.last() => {}
        Input::Answered {
            ask: Ask::More { .. },
            answer,
        } => match answered::<InboxPayload>(answer) {
            Ok(page) => {
                m.more = More::after(page.messages.len());
                keeps = kept(&page.messages);
                m.after.extend(page.messages);
                if let Reading::Val { v } = &mut m.first.reading {
                    v.accounts = page.accounts;
                }
            }
            Err(e) => m.more = More::Failed(e),
        },
        Input::Held {
            ask: Hold::Intents,
            reading,
            ..
        } => {
            if let Reading::Val { v } = read(reading) {
                m.intents = v;
            }
        }
        Input::Answered {
            ask: Ask::Cancel { .. },
            answer,
        } => {
            return match answered::<Outcome>(answer) {
                Ok(Outcome::Answered {
                    answer: Said::Taken,
                    ..
                }) => vec![Effect::Again {
                    path: Question::Watches.path(),
                }],
                Ok(Outcome::Already | Outcome::Answered { .. }) => Vec::new(),
                Err(words) => vec![Effect::Toast { words }],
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

/// The control closes the watch; while the box has not answered it says so, and a refusal stays
/// beside it, in the box's words, until the person asks again.
fn cancel(m: &Model, w: &MailWatch) -> Node<Msg> {
    let idle = || {
        view! { Button "act act-cancel" {Type => "button", AriaLabel => format!("Stop watching for {}", what(w))} @click(Msg::Cancel(w.id.clone())) ["Cancel"] }
    };
    let asked = runtime::Act::CancelWatch {
        watch: w.id.clone(),
    };
    match m.intents.about(|i| *i == asked, |_| false) {
        Shown::Pending | Shown::Taken => {
            view! { Span "watchdoing" [inline_wait(), "Cancelling…"] }
        }
        Shown::Refused { e } => view! { Span "watchdoing" [para("problem", e), idle()] },
        Shown::Unanswered { e } => {
            view! { Span "watchdoing" [para("problem", unanswered(&e)), idle()] }
        }
        Shown::Absent => idle(),
    }
}

fn watch_row(m: &Model, w: &MailWatch) -> Node<Msg> {
    let cancel = match m.flags.context.gate {
        Gate::Writes => Some(cancel(m, w)),
        Gate::Reads | Gate::Views => None,
    };
    let until = when(&m.flags.context.offsets, &w.until);
    view! { Li "watchrow" {Data("watch") => &w.id} [
        view! { Span "watchwhat" [format!("Watching for {}, until {until}", what(w))] },
        cancel,
    ] }
}

// An honest `<a>`: unlike a card, a row holds no buttons.
fn row(m: &Model, r: &MailRow) -> Node<Msg> {
    view! { A "mailrow" {Href => Place::Message(&r.id).href()} [
        view! { Div "mailmeta" [
            view! { Span "mailsender" {Title => &r.sender} [sender(r)] },
            view! { Span "mailwhen" [arrived(&m.flags.context.offsets, r)] },
        ] },
        view! { Div "mailsubject" [subject(r)] },
        view! { Div "mailchips" [account(r), (r.container != "inbox").then(|| folder(r)), decided(r), todo(r), held(r)] },
    ] }
}

// From the box's roster, so a filter can find what is not shown.
fn accounts(m: &Model, accounts: &[String]) -> Node<Msg> {
    let link = |value: &str, label: &str| {
        let on = value == m.flags.account;
        let href = Place::Mail {
            query: &m.flags.query,
            account: value,
        }
        .href();
        let class = if on { "chipbtn on" } else { "chipbtn" };
        view! { A {Class => class, Href => href, AriaCurrent => on.then_some("true")} [label] }
    };
    let links: Vec<_> = accounts.iter().map(|a| link(a, a)).collect();
    view! { Div "facets" [view! { Div "chiprow" [link("", "All"), links] }] }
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
        view! { Span "countnote" ["newest first; the badge is what triage made of it"] },
    ] };
    let list = if shown.is_empty() {
        view! { Div "maillist" [para("empty", if m.flags.query.is_empty() {
            "Nothing in the inbox for this account."
        } else {
            "No message in the local corpus matches that query."
        })] }
    } else {
        view! { Div "maillist" => shown.iter().map(|r| (key(r), row(m, r))) }
    };
    let failed = match &m.more {
        More::Failed(e) => Some(para("problem", e.as_str())),
        More::Open | More::Asking | More::Ended => None,
    };
    let foot = view! { Div "mailfoot" {Hidden => shown.is_empty() || m.more == More::Ended} [
        view! { Button "morebtn" {Type => "button", Disabled => m.more == More::Asking} @click(Msg::More) ["Load more", mark(crate::part::Mark::Chevron)] },
        failed,
    ] };
    let watches = (!watches.is_empty()).then(|| {
        view! { Ul "watchlist" {AriaLabel => "Watches on expected mail"} => watches.iter().map(|w| (w.id.clone(), watch_row(m, w))) }
    });
    vec![
        watches,
        Some(accounts(m, &first.accounts)),
        Some(count),
        Some(list),
        Some(foot),
    ]
    .into_iter()
    .flatten()
    .collect()
}
