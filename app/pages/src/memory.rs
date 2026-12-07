//! `#/secretary/memory`: every fact the secretary keeps, each with Forget, and the summaries of
//! the owner's words a conversation is told, each with Wrong.

use suzatary_api::wire::{RecordPayload, RecordSummary};
use suzatary_memory::secretary::memory::{FactId, Kind};
use suzatary_topics::wire::topics::{FactRow, FactSaid, MemoryPayload, SaidOn};
use viewtree::Attr::{Class, Data, Disabled, Type};
use viewtree::kit::{Reading, para};
use viewtree::{Node, Program, view};

use crate::card::unanswered;
use crate::chrome::{self, Chrome, Masthead, Shape, callout, counted, empty, inline_wait, link};
use crate::intents::{Intents, Shown};
use crate::places::{Place, Question};
use crate::runtime::Opened;
use crate::runtime::{
    self, AppEffect, Context, Effect, Gate, Input, Listening, Local, Outcome, Said, Secret, Told,
};
use prosopon::Nothing;
use prosopon::{Held, Slot, answered, hold, read, watch};

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Ord, Eq)]
pub enum Hold {
    Memory,
    Record,
    Intents,
}

viewtree::kinded!(Hold: Memory, Record, Intents);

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

    /// The reading the act changes, read again once it is done.
    fn rereads(&self) -> Question<'static> {
        match self {
            Act::Forget(_) => Question::Memory,
            Act::Retract(_) => Question::Record,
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

pub type Ask = Act;

#[derive(Debug, Clone)]
pub struct Model {
    context: Context,
    memory: Held<MemoryPayload>,
    record: Held<RecordPayload>,
    intents: Intents,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Host(Box<Input<Hold, Act>>),
    Back,
    Retry,
    Run(Act),
}

#[derive(Debug)]
pub enum Memory {}

const READS: [Question<'static>; 2] = [Question::Memory, Question::Record];

impl Program for Memory {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect<Act>;
    type Flags = Opened<Nothing>;
    type Slot = Slot<Hold, Ask>;
    type Sub = runtime::Sub;

    fn init(o: Opened<Nothing>) -> (Model, Vec<Self::Effect>) {
        let m = Model {
            context: o.context,
            memory: Held::loading(),
            record: Held::loading(),
            intents: Intents::default(),
        };
        (m, Vec::new())
    }

    fn subscriptions(_: &Model) -> Listening<Hold, Ask> {
        [Hold::Memory, Hold::Record]
            .into_iter()
            .zip(READS)
            .map(|(ask, q)| hold(ask, q.path()))
            .chain([watch(Hold::Intents, Local::Intents)])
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
                } => m.memory = Held::of(reading, behind),
                Input::Held {
                    ask: Hold::Record,
                    reading,
                    behind,
                } => m.record = Held::of(reading, behind),
                Input::Held {
                    ask: Hold::Intents,
                    reading,
                    ..
                } => {
                    if let Reading::Val { v } = read(reading) {
                        m.intents = v;
                    }
                }
                Input::Heard { ask, .. } | Input::Opened { ask } | Input::Lost { ask } => {
                    match ask {}
                }
                Input::Answered { ask, answer } => {
                    return match answered::<Outcome>(answer) {
                        Ok(Outcome::Answered {
                            answer: Said::Taken,
                            ..
                        }) => vec![Effect::Again {
                            path: ask.rereads().path(),
                        }],
                        Ok(Outcome::Already | Outcome::Answered { .. }) => Vec::new(),
                        Err(words) => vec![Effect::Toast { words }],
                    };
                }
            },
            Msg::Back => {
                return vec![Effect::Back {
                    fallback: Place::Secretary(&[]).href(),
                }];
            }
            Msg::Retry => return READS.map(|q| Effect::Again { path: q.path() }).into(),
            // A second tap of an act the tab already asked is one ask: the intents answer it `Already`.
            Msg::Run(act) => {
                return vec![Effect::Other(AppEffect::Act {
                    act: act.asked(),
                    ask: act,
                    secret: Secret::None,
                    told: Told::Held,
                })];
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
            back: Some(("Secretary", Msg::Back)),
            legend,
            now: Vec::new(),
            shape: Shape::Rows,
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

const KINDS: [(Kind, &str, &str); 4] = [
    (Kind::Owner, "owner", "About you"),
    (Kind::Person, "person", "People"),
    (Kind::Preference, "preference", "Preferences"),
    (Kind::Standing, "standing", "Standing instructions"),
];

fn body(m: &Model, p: &MemoryPayload, r: &Reading<RecordPayload>) -> Vec<Node<Msg>> {
    let mut out: Vec<Node<Msg>> = KINDS
        .iter()
        .filter_map(|&(k, name, label)| {
            let facts: Vec<Node<Msg>> = p
                .facts
                .iter()
                .filter(|f| f.kind == k)
                .map(|f| fact(m, f))
                .collect();
            (!facts.is_empty()).then(|| {
                group(
                    Some(name),
                    "memorygroup",
                    label,
                    counted(facts.len(), "fact", "facts"),
                    facts,
                )
            })
        })
        .collect();
    if out.is_empty() {
        out.push(empty("Nothing remembered yet."));
    }
    let summaries = "Summaries of what you said";
    match r {
        Reading::Val { v: r } if r.summaries.is_empty() => {}
        Reading::Val { v: r } => {
            let rows: Vec<Node<Msg>> = r.summaries.iter().map(|s| summary(m, s)).collect();
            let count = counted(rows.len(), "summary", "summaries");
            out.push(group(
                None,
                "memorygroup recordgroup",
                summaries,
                count,
                rows,
            ));
        }
        Reading::Loading => out.push(record_note(summaries, "Reading the summaries…", None)),
        Reading::Error { e } => out.push(record_note(
            summaries,
            &format!("The summaries did not read: {e}. "),
            Some(chrome::retry(Msg::Retry)),
        )),
    }
    out.push(callout("Forgetting erases", view! { P ["A forgotten fact leaves the memory's file, not only this list. A conversation that quoted it keeps its words. A summary marked Wrong is deleted and written again from your lines."] }));
    out
}

/// The record's section while it has no rows to show: why, in words.
fn record_note(label: &str, note: &str, retry: Option<Node<Msg>>) -> Node<Msg> {
    view! { Section "recordpending" [
        view! { Div "memoryhead" [view! { Span "grouplabel" [label] }] },
        view! { P "recordnote" [note, retry] },
    ] }
}

fn group(
    kind: Option<&str>,
    class: &str,
    label: &str,
    count: String,
    rows: Vec<Node<Msg>>,
) -> Node<Msg> {
    view! { Section {Class => class, Data("kind") => kind} [
        view! { Div "memoryhead" [view! { Span "grouplabel" [label] }, view! { Span "groupcount" [count] }] },
        view! { Ul "memoryfacts" [rows] },
    ] }
}

/// The conversation windowed at the turn, or the card a tap answered; in its own words unless
/// `words` says otherwise.
fn said(class: &str, s: &SaidOn, words: Option<String>) -> Node<Msg> {
    let (id, card, at, own) = match s {
        SaidOn::Turn {
            conversation: c,
            turn,
        } => (
            c,
            String::new(),
            Some(*turn),
            format!("said in {c}, turn {turn}"),
        ),
        SaidOn::Tapped {
            conversation: c,
            proposal: p,
        } => (
            c,
            format!("proposal:{c}/{p}"),
            None,
            format!("tapped in {c}, card {p}"),
        ),
    };
    link(
        class,
        Place::Conversation {
            id,
            reference: &card,
            focus: false,
            at,
        },
        words.unwrap_or(own),
    )
}

/// The round that said it, or the facts it replaced and where each was said.
fn provenance(s: &FactSaid) -> Node<Msg> {
    match s {
        FactSaid::Said { on } => said("memorysaid", on, None),
        FactSaid::Merged {
            from,
            origins,
            round,
        } => {
            let from: Vec<String> = from.iter().map(|id| format!("fact {id}")).collect();
            let merged = said(
                "memorymerged",
                round,
                Some(format!("merged from {}", from.join(", "))),
            );
            let origins: Vec<Node<Msg>> = origins
                .iter()
                .map(|o| said("memorysaid", o, None))
                .collect();
            view! { Span "memoryprovenance" [merged, origins] }
        }
    }
}

/// Offered only to a login that writes. While the box has not answered the ask it says so; a refusal
/// stays beside the control, in the box's words, until the person asks again.
fn act(m: &Model, class: &str, label: &str, a: Act) -> Option<Node<Msg>> {
    let idle =
        |a: Act| view! { Button {Type => "button", Class => class} @click(Msg::Run(a)) [label] };
    (m.context.gate == Gate::Writes).then(|| {
        let asked = a.asked();
        match m.intents.about(|i| *i == asked, |_| false) {
            Shown::Pending | Shown::Taken => {
                view! { Span "memorydoing" [inline_wait(), a.doing()] }
            }
            Shown::Refused { e } => view! { Span "memorydoing" [para("problem", e), idle(a)] },
            Shown::Unanswered { e } => {
                view! { Span "memorydoing" [para("problem", unanswered(&e)), idle(a)] }
            }
            Shown::Absent => idle(a),
        }
    })
}

fn row(
    class: &str,
    data: (&'static str, String),
    text: &str,
    foot: Vec<Option<Node<Msg>>>,
) -> Node<Msg> {
    view! { Li {Class => class, Data(data.0) => data.1} [para("memoryfacttext", text), view! { Div "memoryfactfoot" [foot] }] }
}

fn fact(m: &Model, f: &FactRow) -> Node<Msg> {
    let forget = act(m, "act forget", "Forget", Act::Forget(f.id));
    row(
        "memoryfact",
        ("fact", f.id.to_string()),
        &f.fact,
        vec![Some(provenance(&f.said)), forget],
    )
}

fn summary(m: &Model, s: &RecordSummary) -> Node<Msg> {
    let wrong = act(m, "act retract", "Wrong", Act::Retract(s.node.clone()));
    let lines = format!(
        "of {} {}",
        s.lines,
        suzatary_base::spelling::plural(s.lines, "line", "lines")
    );
    row(
        "memoryfact recordsummary",
        ("node", s.node.clone()),
        &s.text,
        vec![Some(view! { Span "memorysaid" [lines] }), wrong],
    )
}
