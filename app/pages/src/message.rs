//! One message: its body as text (mail is never markup here), its links, headers and todos.

use prodrome_json::FromJson;
use suzatary_api::wire::MailPage;
use suzatary_todo::wire::todo::{Block, Entry};
use ts_rs::TS;
use viewtree::Attr::{Class, Data, Href, Title};
use viewtree::kit::{Reading, para};
use viewtree::{Node, Program, view};

use crate::chrome::{self, Chrome, Masthead, Shape, Width};

use crate::held::Folded;
use crate::mailrow::{account, body, decided, folder, onward, remembered, subject};
use crate::part::PieKind;
use crate::places::{Place, Question};
use crate::runtime::Opened;
use crate::runtime::{self, Context, Effect, Input, Listening, Local};
use crate::todoparts::{self, Asked, Verb, acts, chips, is_open, press};
use crate::zone::{Offset, minute};
use components::{Disclosure, Fold, Folds};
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

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Act(Asked),
    Reread,
}

viewtree::kinded!(Ask: Act, Reread);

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
    /// Whether the headers are open.
    headers: Folds<Headers, 1>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Headers;

#[derive(Debug, Clone)]
pub enum Msg {
    Host(Box<Input<Hold, Ask>>),
    Back,
    Retry,
    Act(String, Verb),
    Headers(Fold),
}

#[derive(Debug)]
pub enum Message {}

type Fx = Effect<Ask>;

fn read_page(a: Answer) -> Result<Read, String> {
    match a {
        Answer::Refused { status: 404, words } => Ok(Read::Gone(words)),
        read @ (Answer::Done { .. } | Answer::Refused { .. } | Answer::Unreached) => {
            answered(read).map(|p| Read::Found(Box::new(p)))
        }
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
            headers: Folds::new(),
        };
        (m, Vec::new())
    }

    crate::runtime::holds_input!();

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
                    ..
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
                    return match ask {
                        Ask::Act(asked) => asked.answered(&m.at.chain, answer, Ask::Act),
                        Ask::Reread => Vec::new(),
                    };
                }
                Input::Moved { .. } | Input::Kept { .. } => {}
                Input::Added { ask, .. }
                | Input::Heard { ask, .. }
                | Input::Opened { ask }
                | Input::Lost { ask } => match ask {},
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
                    ask: Ask::Reread,
                    path: Question::Message(&m.at.id).path(),
                }];
            }
            Msg::Headers(to) => {
                m.headers.set(Headers, to).ok();
            }
            Msg::Act(todo, verb) => {
                return m.entry(&todo).map_or_else(Vec::new, |e| {
                    press(&m.at.chain, e, m.context.gate, verb, Ask::Act)
                });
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

/// A todo the message names: its title opens it, its chips, what it waits on, and its acts (`todoparts::offered`)
/// while this login writes. A closed one dims and stays.
fn card(m: &Model, e: &Entry) -> (String, Node<Msg>) {
    let id = e.todo.as_str();
    let waiting = e
        .authored
        .as_ref()
        .map(|a| a.waiting_on.as_str())
        .filter(|w| !w.is_empty());
    let acts = acts(e, m.context.gate, "cardact", |v| Msg::Act(id.to_owned(), v));
    let node = view! { Article {Class => if is_open(e) { "card" } else { "card resolved" }, Data("todo") => id.to_owned()} [
        view! { A "cardopen" {Href => Place::Todo(id).href()} [chrome::value(todoparts::Standing::of_entry(e), PieKind::Judgement), todoparts::title(Some(e), id)] },
        chips(e),
        waiting.map(|w| view! { P "waiting" [view! { Span "waitlabel" ["waiting on "] }, view! { Span "waitingtext" [todoparts::preview(w)] }] }),
        (!acts.is_empty()).then(|| view! { Div "cardfoot" [acts] }),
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
            .drawn("", Msg::Headers(fold.flip()), || vec![view! { Dl {Class => "facts mailfacts"} [facts] }]),
    ] }
}
