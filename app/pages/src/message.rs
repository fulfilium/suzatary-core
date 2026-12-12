//! One message: its body as text (mail is never markup here), its links, headers and todos.

use prodrome_json::FromJson;
use suzatary_api::wire::MailPage;
use suzatary_todo::wire::todo::{Block, Entry};
use ts_rs::TS;
use viewtree::Attr::{Class, Data, Disabled, Href, Title, Type};
use viewtree::kit::{Reading, para};
use viewtree::{Node, Program, view};

use crate::chrome::{self, Chrome, Masthead, Shape, Width};
use crate::folds::Folds;
use crate::held::Folded;
use crate::mailrow::{account, body, decided, folder, onward, remembered, subject};
use crate::part::PieKind;
use crate::places::{Place, Question};
use crate::runtime::Opened;
use crate::runtime::{self, Context, Effect, Gate, Input, Listening, Local};
use crate::todoparts::{self, Acting, Asked, chips, finish, is_open};
use crate::zone::{Offset, minute};
use components::{Disclosure, Fold};
use prosopon::{Behind, Slot, answered, hold, read, watch};
use viewtree::Answer;

/// Its notmuch id or a prefix of its hash.
#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "MessageAt")]
pub struct At {
    pub id: String,
    pub chain: String,
}

#[derive(Debug, Clone, PartialEq, PartialOrd, Ord, Eq)]
pub enum Hold {
    Page,
    Fold,
}

viewtree::kinded!(Hold: Page, Fold);

pub type Ask = Asked;

/// A 404 is a fact about the maildir (its account removed with its mail, or never synced), drawn
/// as `Gone`, never a Retry.
#[derive(Debug, Clone)]
pub(crate) enum Read {
    Found(Box<MailPage>),
    Gone(String),
}

#[derive(Debug, Clone)]
pub struct Model {
    context: Context,
    at: At,
    reading: Reading<Read>,
    behind: Option<Behind>,
    fold: Option<Folded>,
    running: std::collections::BTreeSet<String>,
    /// Whether the headers are open.
    headers: Folds<Headers, 1>,
}

/// The one fold of the page: the mail's headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Headers;

#[derive(Debug, Clone)]
pub enum Msg {
    Host(Box<Input<Hold, Ask>>),
    Back,
    Retry,
    Done(String),
    /// The headers open or shut.
    Headers(Fold),
}

#[derive(Debug)]
pub enum Message {}

type Fx = Effect<Ask>;

fn read_page(a: Answer) -> Result<Read, String> {
    match a {
        Answer::Refused { status: 404, words } => Ok(Read::Gone(words)),
        Answer::Refused { words, .. } => Err(words),
        Answer::Done { body } => answered(Answer::Done { body }).map(|p| Read::Found(Box::new(p))),
    }
}

/// The todos a message names, in the box's order, each as the tab's fold holds it where the fold
/// holds it: an act this tab took shows before the box hears of it. A decision is no todo: it is
/// the Inbox's.
#[must_use]
pub(crate) fn shown<'a>(named: &'a [Entry], fold: Option<&'a Folded>) -> Vec<&'a Entry> {
    named
        .iter()
        .map(|e| fold.and_then(|f| f.entry(&e.todo)).unwrap_or(e))
        .filter(|e| {
            !e.authored
                .as_ref()
                .is_some_and(|a| a.block == Block::Decision)
        })
        .collect()
}

impl Model {
    /// The row a card of this page draws for `todo`.
    fn entry(&self, todo: &str) -> Option<&Entry> {
        match &self.reading {
            Reading::Val { v: Read::Found(p) } => shown(&p.todos, self.fold.as_ref())
                .into_iter()
                .find(|e| e.todo == todo),
            Reading::Val { v: Read::Gone(_) } | Reading::Loading | Reading::Error { .. } => None,
        }
    }
}

impl Program for Message {
    type Model = Model;
    type Msg = Msg;
    type Effect = Fx;
    type Flags = Opened<At>;
    type Slot = Slot<Hold, Ask>;
    type Sub = runtime::Sub;

    fn init(Opened { context, at }: Opened<At>) -> (Model, Vec<Fx>) {
        let m = Model {
            context,
            at,
            reading: Reading::Loading,
            behind: None,
            fold: None,
            running: std::collections::BTreeSet::new(),
            headers: Folds::new(),
        };
        (m, Vec::new())
    }

    fn subscriptions(m: &Model) -> Listening<Hold, Ask> {
        [
            hold(Hold::Page, Question::Message(&m.at.id).path()),
            watch(Hold::Fold, Local::Fold),
        ]
        .into_iter()
        .collect()
    }

    fn update(m: &mut Model, msg: Msg) -> Vec<Fx> {
        match msg {
            Msg::Host(input) => match *input {
                Input::Context(c) => m.context = c,
                Input::Held {
                    ask: Hold::Page,
                    reading,
                    behind,
                } => {
                    m.reading = match reading {
                        Reading::Loading => Reading::Loading,
                        Reading::Error { e } => Reading::Error { e },
                        Reading::Val { v } => match read_page(v) {
                            Ok(v) => Reading::Val { v },
                            Err(e) => Reading::Error { e },
                        },
                    };
                    m.behind = behind;
                    return match &m.reading {
                        Reading::Val { v: Read::Found(p) } => remembered(&p.message.row)
                            .iter()
                            .map(|(r, subject)| crate::named::keep_subject(r, subject))
                            .collect(),
                        Reading::Val { v: Read::Gone(_) }
                        | Reading::Loading
                        | Reading::Error { .. } => Vec::new(),
                    };
                }
                Input::Held {
                    ask: Hold::Fold,
                    reading,
                    ..
                } => {
                    if let Reading::Val { v } = read::<Option<Folded>>(reading) {
                        m.fold = v;
                    }
                }
                Input::Answered { ask, answer } => {
                    // Done is sealed in this tab, so its first answer is its last.
                    if let Asked::Act { todo, .. } = &ask {
                        m.running.remove(todo);
                    }
                    return ask.answered(&m.at.chain, answer);
                }
                Input::Heard { ask, .. } | Input::Opened { ask } | Input::Lost { ask } => {
                    match ask {}
                }
            },
            Msg::Back => {
                return vec![Effect::Back {
                    fallback: Place::Mail {
                        query: "",
                        account: "",
                    }
                    .href(),
                }];
            }
            Msg::Retry => {
                return vec![Effect::Again {
                    path: Question::Message(&m.at.id).path(),
                }];
            }
            Msg::Headers(to) => m.headers.set(Headers, to),
            Msg::Done(todo) => {
                let Some(verb) = m.entry(&todo).filter(|e| is_open(e)).map(finish) else {
                    return Vec::new();
                };
                if m.context.gate != Gate::Writes || !m.running.insert(todo.clone()) {
                    return Vec::new();
                }
                return vec![Asked::begin(&m.at.chain, &todo, Acting::Verb(verb))];
            }
        }
        Vec::new()
    }

    fn view(m: &Model) -> Node<Msg> {
        let held = match &m.reading {
            Reading::Val { v } => Some(v),
            Reading::Loading | Reading::Error { .. } => None,
        };
        let offsets = &m.context.offsets;
        let c = Chrome {
            class: "mailmessage",
            title: match held {
                Some(Read::Found(p)) => subject(&p.message.row).to_owned(),
                Some(Read::Gone(_)) | None => "Message".to_owned(),
            },
            masthead: Masthead::Page,
            width: Width::Column,
            back: Some(("Mail", Msg::Back)),
            legend: Some(legend(offsets, held)),
            now: Vec::new(),
            shape: Shape::Lines,
        };
        let status = chrome::status(&m.reading, m.behind.as_ref(), offsets, Msg::Retry);
        let body = match held {
            Some(Read::Found(p)) => found(m, p),
            Some(Read::Gone(said)) => gone(&m.at.id, said),
            None => Vec::new(),
        };
        chrome::page(c, status, body)
    }
}

fn legend(offsets: &[Offset], v: Option<&Read>) -> String {
    match v {
        Some(Read::Found(p)) => {
            let row = &p.message.row;
            match row.date.map(|d| minute(offsets, &d.isoformat())) {
                Some(at) if !at.is_empty() => format!("{} · {at}", row.sender),
                Some(_) | None => row.sender.clone(),
            }
        }
        Some(Read::Gone(_)) | None => String::new(),
    }
}

fn gone(id: &str, said: &str) -> Vec<Node<Msg>> {
    vec![
        view! { Code "mailid" [id] },
        para(
            "legend mailgone",
            format!("{}.", suzatary_base::spelling::capitalised(said)),
        ),
        para(
            "legend",
            "The sync window is INBOX + 7 days; anything older or elsewhere needs a search of older mail.",
        ),
    ]
}

/// A todo the message names: its title opens it, its chips, what it waits on, and Done while it
/// is open and this login writes. A closed one dims and stays.
fn card(m: &Model, e: &Entry) -> (String, Node<Msg>) {
    let id = e.todo.as_str();
    let waiting = e
        .authored
        .as_ref()
        .map(|a| a.waiting_on.as_str())
        .filter(|w| !w.is_empty());
    let done = (m.context.gate == Gate::Writes && is_open(e)).then(|| {
        let v = finish(e);
        view! { Button {Type => "button", Class => format!("{} cardact", v.class()), Disabled => m.running.contains(id)} @click(Msg::Done(id.to_owned())) [v.label()] }
    });
    let node = view! { Article {Class => if is_open(e) { "card" } else { "card resolved" }, Data("todo") => id.to_owned()} [
        view! { A "cardopen" {Href => Place::Todo(id).href()} [chrome::value(todoparts::Standing::of_entry(e), PieKind::Judgement), todoparts::title(Some(e), id)] },
        chips(e),
        waiting.map(|w| view! { P "waiting" [view! { Span "waitlabel" ["waiting on "] }, view! { Span "waitingtext" [todoparts::preview(w)] }] }),
        done.map(|b| view! { Div "cardfoot" [b] }),
    ] };
    (id.to_owned(), node)
}

fn found(m: &Model, p: &MailPage) -> Vec<Node<Msg>> {
    let message = &p.message;
    let row = &message.row;
    let thread = (!message.thread.is_empty()).then(|| {
        onward(
            "threadlink",
            Place::Thread(&message.thread),
            "Whole conversation",
        )
    });
    // Every URL is shown beside its label, which is the sender's claim.
    let links = (!message.links.is_empty()).then(|| {
        let items: Vec<_> = message
            .links
            .iter()
            .map(|l| {
                let label = (!l.label.is_empty()).then(|| view! { Span "linklabel" [l.label.as_str()] });
                view! { Li [label, view! { A "linkurl" {Href => &l.url, Title => &l.url} [l.url.as_str()] }] }
            })
            .collect();
        view! { Div [view! { H2 [format!("Links ({})", message.links.len())] }, view! { Ul "maillinks" [items] }] }
    });
    let todos = shown(&p.todos, m.fold.as_ref());
    let said = if todos.is_empty() {
        "No todo on the chain names this message as its source."
    } else {
        "Every todo whose latest record names this message. The numbers are today's."
    };
    let cut = message.truncated.then(|| {
        para(
            "legend",
            "Cut at 200 KB — the rest is in the maildir, not on this page.",
        )
    });
    let cards: Vec<(String, Node<Msg>)> = todos.iter().map(|e| card(m, e)).collect();
    [
        // The reference the secretary beside this page talks about: its row's hash, the text a
        // round carries, whatever id the address named it by (`dock::Named`).
        Some(
            view! { Div "mailchips" {Data("about") => format!("mail:{}", row.hash), Data("for") => Place::Message(&m.at.id).href()} [account(row), folder(row), decided(row), thread] },
        ),
        Some(body(&message.body)),
        cut,
        links,
        Some(view! { H2 [format!("Todos from this mail ({})", todos.len())] }),
        Some(para("legend", said)),
        (!cards.is_empty()).then(|| view! { Div "cards" => cards }),
        Some(headers(p, m.headers.of(&Headers, Fold::Shut))),
    ]
    .into_iter()
    .flatten()
    .collect()
}

// Collapsed: open, it would repeat the title and push the body below a phone's fold.
fn headers(p: &MailPage, fold: Fold) -> Node<Msg> {
    let row = &p.message.row;
    let fact = |name: &str, value: Node<Msg>| vec![view! { Dt [name] }, view! { Dd [value] }];
    let mut facts: Vec<Node<Msg>> = p
        .message
        .headers
        .iter()
        .flat_map(|h| {
            fact(
                &h.name.to_lowercase(),
                viewtree::node::text(h.value.as_str()),
            )
        })
        .collect();
    let account = if row.account.is_empty() {
        "—"
    } else {
        &row.account
    };
    let short: String = suzatary_base::spelling::shorten(&row.hash, 16).to_owned();
    facts.extend(fact("account", viewtree::node::text(account)));
    facts.extend(fact("folder", viewtree::node::text(row.container.as_str())));
    facts.extend(fact(
        "hash",
        view! { Code "hash" {Title => &row.hash} [short] },
    ));
    facts.extend(fact("id", view! { Code "mailid" [row.id.as_str()] }));
    view! { Div "why" [
        Disclosure::new("Headers", fold, "mailheaders")
            .drawn(Msg::Headers(fold.flip()), || vec![view! { Dl {Class => "facts mailfacts"} [facts] }]),
    ] }
}
