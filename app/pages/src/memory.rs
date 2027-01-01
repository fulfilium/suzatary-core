//! `#/secretary/memory`: every fact the secretary keeps, each with Forget, and the summaries of
//! the owner's words a conversation is told, each with Wrong.

use components::{Answered, Empty, Go, Sentence, link, rows, section};
use prosopon::ToastKind;
use suzatary_api::wire::{RecordPayload, RecordSummary};
use suzatary_memory::secretary::memory::{FactId, Kind};
use suzatary_topics::wire::topics::{FactRow, FactSaid, MemoryPayload, SaidOn};
use viewtree::kit::Reading;
use viewtree::{Node, Program, view};

use crate::chrome::{self, Chrome, Masthead, callout, counted};
use crate::listed::asking;
use crate::pending::{Asks, Heard};
use crate::places::{Place, Question};
use crate::runtime::Opened;
use crate::runtime::{self, Context, Effect, Gate, Input, Kept, Listening, Local};
use prosopon::Nothing;
use prosopon::{Held, Slot, answered, hold, read, watch};

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Ord, Eq)]
pub enum Hold {
    Memory,
    Record,
    Asks,
}

viewtree::kinded!(Hold: Memory, Record, Asks);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Act {
    Forget(FactId),
    /// Write a summary again from the owner's lines.
    Retract(String),
}

viewtree::kinded!(Act: Forget, Retract);

impl Act {
    /// What the tab asks of the box.
    fn asked(&self) -> runtime::Act {
        match self {
            Act::Forget(id) => runtime::Act::Forget { fact: *id },
            Act::Retract(node) => runtime::Act::Retract { node: node.clone() },
        }
    }

    /// The reading a done ask changes, which this page reads again; none for an ask of another page.
    fn rereads(done: &runtime::Act) -> Option<Question<'static>> {
        match done {
            runtime::Act::Forget { .. } => Some(Question::Memory),
            runtime::Act::Retract { .. } => Some(Question::Record),
            runtime::Act::LetGoRow { .. }
            | runtime::Act::CancelWatch { .. }
            | runtime::Act::Build { .. }
            | runtime::Act::Replace { .. }
            | runtime::Act::Register { .. }
            | runtime::Act::Write { .. }
            | runtime::Act::Topic { .. } => None,
        }
    }

    /// What the control says while the box has not answered.
    fn doing(&self) -> &'static str {
        match self {
            Act::Forget(_) => "Forgetting…",
            Act::Retract(_) => "Retracting…",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Run(Act),
    Reread,
}

viewtree::kinded!(Ask: Run, Reread);

#[derive(Debug, Clone)]
pub struct Model {
    context: Context,
    memory: Held<MemoryPayload>,
    record: Held<RecordPayload>,
    asks: Heard,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Host(Box<Input<Hold, Ask>>),
    Retry,
    Run(Act),
}

#[derive(Debug)]
pub enum Memory {}

const READS: [Question<'static>; 2] = [Question::Memory, Question::Record];

impl Program for Memory {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect<Ask>;
    type Flags = Opened<Nothing>;
    type Slot = Slot<Hold, Ask>;
    type Sub = runtime::Sub;

    fn init(o: Opened<Nothing>) -> (Model, Vec<Self::Effect>) {
        let m = Model {
            context: o.context,
            memory: Held::loading(),
            record: Held::loading(),
            asks: Heard::default(),
        };
        (m, Vec::new())
    }

    crate::runtime::holds_input!();

    fn subscriptions(_: &Model) -> Listening<Hold, Ask> {
        [Hold::Memory, Hold::Record]
            .into_iter()
            .zip(READS)
            .map(|(ask, q)| hold(ask, q.path()))
            .chain([watch(Hold::Asks, Local::Asks)])
            .collect()
    }

    fn update(m: &mut Model, msg: Msg) -> Vec<Self::Effect> {
        match msg {
            Msg::Host(input) => match *input {
                Input::Context(c) => m.context = c,
                Input::Held {
                    ask: Hold::Memory,
                    reading,
                    behind,
                    ..
                } => m.memory = Held::of(reading, behind),
                Input::Held {
                    ask: Hold::Record,
                    reading,
                    behind,
                    ..
                } => m.record = Held::of(reading, behind),
                Input::Held {
                    ask: Hold::Asks,
                    reading,
                    ..
                } => {
                    if let Reading::Val { v } = read::<Asks>(reading) {
                        // What the box has done since this page saw it waiting is read again.
                        return m
                            .asks
                            .hear(v)
                            .iter()
                            .filter_map(Act::rereads)
                            .map(|q| Effect::Again {
                                ask: Ask::Reread,
                                path: q.path(),
                            })
                            .collect();
                    }
                }
                Input::Changed { ask, .. }
                | Input::Heard { ask, .. }
                | Input::Opened { ask }
                | Input::Lost { ask } => match ask {},
                // What it read arrives through the watch; the answer only ends the wait.
                Input::Moved { .. }
                | Input::Kept { .. }
                | Input::Answered {
                    ask: Ask::Reread, ..
                } => {}
                Input::Answered {
                    ask: Ask::Run(_),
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
            },
            Msg::Retry => {
                return READS
                    .map(|q| Effect::Again {
                        ask: Ask::Reread,
                        path: q.path(),
                    })
                    .into();
            }
            Msg::Run(act) => {
                let asked = act.asked();
                return vec![runtime::act(Ask::Run(act), asked)];
            }
        }
        Vec::new()
    }

    // The facts draw as soon as they answer; the record, a fold of every conversation, follows
    // in its own section.
    fn view(m: &Model) -> Node<Msg> {
        let reading = &m.memory.reading;
        let (legend, body) = match reading {
            Reading::Val { v: p } => (
                Some(format!(
                    "{} of {} facts, background for every conversation.",
                    p.facts.len(),
                    p.cap
                )),
                body(m, p, &m.record.reading),
            ),
            Reading::Loading | Reading::Error { .. } => (None, Vec::new()),
        };
        let c = Chrome {
            class: "memorypage",
            title: "Memory".to_owned(),
            masthead: Masthead::Page,
            width: crate::chrome::Width::Column,
            legend,
            now: Vec::new(),
        };
        let status = chrome::status(
            reading,
            m.memory.behind.as_ref(),
            &m.context.offsets,
            Msg::Retry,
        );
        chrome::page(c, status, body)
    }
}

const KINDS: [(Kind, &str); 4] = [
    (Kind::Owner, "About you"),
    (Kind::Person, "People"),
    (Kind::Preference, "Preferences"),
    (Kind::Standing, "Standing instructions"),
];

const SUMMARIES: &str = "Summaries of what you said";

/// Where no fact or summary stands, the words for that.
fn unheld(empty: impl Into<Empty<Msg>>) -> Node<Msg> {
    let none = Vec::<(String, Node<Msg>)>::new();
    view! { Div "memoryfacts" [rows(none).answered(Answered::In, empty)] }
}

fn body(m: &Model, p: &MemoryPayload, r: &Reading<RecordPayload>) -> Vec<Node<Msg>> {
    let mut out: Vec<Node<Msg>> = KINDS
        .iter()
        .filter_map(|&(k, label)| {
            let facts: Vec<(String, Node<Msg>)> = p
                .facts
                .iter()
                .filter(|f| f.kind == k)
                .map(|f| (f.id.0.to_string(), fact(m, f)))
                .collect();
            (!facts.is_empty()).then(|| {
                let heading = format!("{label} · {}", counted(facts.len(), "fact", "facts"));
                section(heading, view! { Div "memoryfacts" [rows(facts)] })
            })
        })
        .collect();
    if out.is_empty() {
        out.push(unheld("Nothing remembered yet."));
    }
    match r {
        Reading::Val { v: r } if r.summaries.is_empty() => {}
        Reading::Val { v: r } => {
            let summaries: Vec<(String, Node<Msg>)> = r
                .summaries
                .iter()
                .map(|s| (s.node.clone(), summary(m, s)))
                .collect();
            let count = counted(summaries.len(), "summary", "summaries");
            out.push(section(
                format!("{SUMMARIES} · {count}"),
                view! { Div "memoryfacts" [rows(summaries)] },
            ));
        }
        Reading::Loading => out.push(section(SUMMARIES, unheld("Reading the summaries…"))),
        Reading::Error { e } => out.push(section(
            SUMMARIES,
            unheld(Empty::Press(
                format!("The summaries did not read: {e}."),
                "Retry".into(),
                Go::Act(Msg::Retry),
            )),
        )),
    }
    out.push(callout("Forgetting erases", view! { P ["A forgotten fact leaves the memory's file, not only this list. A conversation that quoted it keeps its words. A summary marked Wrong is deleted and written again from your lines."] }));
    out
}

/// The conversation windowed at the turn, or the talk about the card a tap answered; in `words`
/// where given, else in a phrase that names no id.
fn said(s: &SaidOn, words: Option<String>) -> Sentence {
    let card;
    let (place, own) = match s {
        SaidOn::Turn {
            conversation: c,
            turn,
        } => (
            Place::Conversation {
                id: c,
                focus: false,
                at: Some(*turn),
            },
            "said in a conversation",
        ),
        SaidOn::Tapped {
            conversation: c,
            proposal: p,
        } => {
            card = format!("proposal:{c}/{p}");
            (Place::Ask(&card), "tapped on a card")
        }
    };
    link(words.unwrap_or_else(|| own.to_owned()), place.href())
}

/// The round that said it, or how many facts it replaced and where each was said.
fn provenance(s: &FactSaid) -> Vec<Sentence> {
    match s {
        FactSaid::Said { on } => vec![said(on, None)],
        FactSaid::Merged {
            from,
            origins,
            round,
        } => {
            let facts = counted(from.len(), "fact", "facts");
            let merged = said(round, Some(format!("merged from {facts}")));
            std::iter::once(merged)
                .chain(origins.iter().map(|o| said(o, None)))
                .collect()
        }
    }
}

/// A row whose button asks `a`, offered only to a login that writes.
fn row(m: &Model, title: &str, facts: Vec<Sentence>, label: &str, a: Act) -> Node<Msg> {
    let asked = a.asked();
    let writes = m.context.gate == Gate::Writes;
    let standing = writes.then(|| m.asks.standing(&asked)).flatten();
    let doing = a.doing();
    asking(title, facts, standing, label, doing, Msg::Run(a))
}

fn fact(m: &Model, f: &FactRow) -> Node<Msg> {
    row(m, &f.fact, provenance(&f.said), "Forget", Act::Forget(f.id))
}

fn summary(m: &Model, s: &RecordSummary) -> Node<Msg> {
    let lines = format!(
        "of {} {}",
        s.lines,
        suzatary_base::spelling::plural(s.lines, "line", "lines")
    );
    row(
        m,
        &s.text,
        vec![lines.into()],
        "Wrong",
        Act::Retract(s.node.clone()),
    )
}
