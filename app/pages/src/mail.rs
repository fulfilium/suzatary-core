//! Mail by date or any notmuch query, and the owner's watches on mail. Triage's reading is a
//! badge, never a filter, so what it dismissed stays visible. Every string from mail is text.

use components::{Chosen, PlacedChoice};
use prodrome_json::FromJson;
use prosopon::ToastKind;
use suzatary_api::wire::InboxPayload;
use suzatary_mail::mail::MailRow;
use suzatary_triage::wire::triage::{MailWatch, WatchOn, WatchesPayload};
use ts_rs::TS;
use viewtree::Attr::{AriaLabel, Data, Disabled, Href, Title, Type};
use viewtree::kit::{Reading, para};
use viewtree::{Node, Program, view};

use crate::chrome::{self, Chrome, Masthead, Shape, mark};
use crate::form;
use crate::mailrow::{account, arrived, decided, folder, held, remembered, sender, subject, todo};
use crate::pending::{Asks, Heard, Standing};
use crate::places::{PAGE, Place, Question};
use crate::runtime::{
    self, AppEffect, Context, Effect, Gate, Input, Kept, Listening, Local, Secret,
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
    type Cause = runtime::Due;

    fn owes(effect: &Effect<Ask>) -> Vec<runtime::Due> {
        let mut due = runtime::owes(effect);
        if let Effect::Other(runtime::AppEffect::Act {
            act: runtime::Act::CancelWatch { .. },
            ..
        }) = effect
        {
            due.push(runtime::Due::Read("watches".to_owned()));
        }
        due
    }

    fn settles(msg: &Msg) -> Vec<runtime::Due> {
        let Msg::Host(input) = msg else {
            return Vec::new();
        };
        match &**input {
            // The asks store says a cancel in steps: waiting, then declined or done. Each step
            // settles only what it tells, so the refusal that follows the waiting is the person's.
            Input::Held {
                ask: Hold::Asks,
                reading,
                ..
            } => match read::<Asks>(reading.clone()) {
                Reading::Val { v } => {
                    let mut due = Vec::new();
                    for row in &v.asked {
                        match row.standing {
                            Standing::Waiting => due.push(runtime::Due::Landing),
                            Standing::Done | Standing::Found => {
                                due.extend([
                                    runtime::Due::Landing,
                                    runtime::Due::Refusal,
                                    runtime::Due::Read("watches".to_owned()),
                                ]);
                            }
                            Standing::Declined { .. } | Standing::Conflict => {
                                due.push(runtime::Due::Refusal);
                            }
                        }
                    }
                    due.sort();
                    due.dedup();
                    due
                }
                _ => Vec::new(),
            },
            Input::Held {
                ask: Hold::Watches, ..
            } => vec![runtime::Due::Read("watches".to_owned())],
            Input::Held { .. }
            | Input::Answered { .. }
            | Input::Heard { .. }
            | Input::Opened { .. }
            | Input::Lost { .. }
            | Input::Context(_) => Vec::new(),
        }
    }

    fn init(flags: Flags) -> (Model, Vec<Effect<Ask>>) {
        let model = Model {
            typed: flags.query.clone(),
            flags,
            first: Held::loading(),
            watches: Held::loading(),
            after: Vec::new(),
            more: More::Open,
            asks: Heard::default(),
        };
        (model, Vec::new())
    }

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
            Msg::Cancel(id) => vec![Effect::Other(AppEffect::Act {
                act: runtime::Act::CancelWatch { watch: id.clone() },
                ask: Ask::Cancel { id },
                secret: Secret::None,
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
        let current = m.typed.clone();
        let search = view! { Div "searchbox" [form::heard(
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
                let older = m.older_than(&v.messages);
                // Pages the person loaded stay unless the new first page left them nothing to follow.
                if older.is_empty() {
                    m.more = More::after(v.messages.len());
                }
                m.after = older;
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
            ask: Hold::Asks,
            reading,
            ..
        } => {
            if let Reading::Val { v } = read::<Asks>(reading) {
                // A watch the box has closed since this page saw it waiting leaves the list it read.
                if !m.asks.hear(v).is_empty() {
                    keeps.push(Effect::Again {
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

/// The control closes the watch; see `Heard::control` for what it says while the box answers.
fn cancel(m: &Model, w: &MailWatch) -> Option<Node<Msg>> {
    let idle = || {
        view! { Button "act act-cancel" {Type => "button", AriaLabel => format!("Stop watching for {}", what(w))} @click(Msg::Cancel(w.id.clone())) ["Cancel"] }
    };
    let asked = runtime::Act::CancelWatch {
        watch: w.id.clone(),
    };
    m.asks.control(&asked, "watchdoing", "Cancelling…", idle)
}

fn watch_row(m: &Model, w: &MailWatch) -> Node<Msg> {
    let cancel = match m.flags.context.gate {
        Gate::Writes => cancel(m, w),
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
    let option = |value: &str, label: &str| {
        let href = Place::Mail {
            query: &m.flags.query,
            account: value,
        }
        .href();
        (value.to_owned(), label.into(), href)
    };
    let all = std::iter::once(option("", "All"));
    let options = all.chain(accounts.iter().map(|a| option(a, a)));
    let choice = PlacedChoice::new(
        "Account",
        Chosen::Required(m.flags.account.clone()),
        options,
    );
    view! { Div "facets" [choice.view()] }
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
    let foot = (!shown.is_empty() && m.more != More::Ended).then(|| view! { Div "mailfoot" [
        view! { Button "morebtn" {Type => "button", Disabled => m.more == More::Asking} @click(Msg::More) ["Load more", mark(crate::part::Mark::Chevron)] },
        failed,
    ] });
    let watches = (!watches.is_empty()).then(|| {
        view! { Ul "watchlist" {AriaLabel => "Watches on expected mail"} => watches.iter().map(|w| (w.id.clone(), watch_row(m, w))) }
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
