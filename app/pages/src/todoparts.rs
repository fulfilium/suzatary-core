//! What every page says of a todo: its acts, its title, its number and its chips.

use serde::{Deserialize, Serialize};
use suzatary_todo::wire::todo::{Authored, Block, Entry, EntryState, Fulfillment, Loop, Neighbour};
use ts_rs::TS;
use viewtree::Attr::{AriaLabel, Class, Role, Title};
use viewtree::{Node, view};

use crate::chrome::{chip, pct, percent, pie};
use crate::runtime::{Effect, Lifecycle};

/// An act on a todo: a lifecycle event this tab's core spells, or a confirmation the box prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[ts(rename = "TodoVerb")]
pub enum Verb {
    Done,
    Tend,
    Cancel,
    Reopen,
    /// Take an unconfirmed record as this login's own.
    Confirm,
}

/// How an act reaches the chain: an event the tab spells, or one the box prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spelled {
    Here(Lifecycle),
    /// The box prints it (`POST …/author`).
    ByTheBox,
}

impl Verb {
    #[must_use]
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Verb::Done => "Done",
            Verb::Tend => "Did it",
            Verb::Cancel => "Cancel",
            Verb::Reopen => "Reopen",
            Verb::Confirm => "Confirm",
        }
    }

    /// Its button's class, beside `act`.
    #[must_use]
    pub(crate) const fn class(self) -> &'static str {
        match self {
            Verb::Done => "act act-done",
            Verb::Tend => "act act-tend",
            Verb::Cancel => "act act-cancel",
            Verb::Reopen => "act act-reopen",
            Verb::Confirm => "act act-confirm",
        }
    }

    /// What the toast says once it is done.
    #[must_use]
    pub(crate) const fn said(self) -> &'static str {
        match self {
            Verb::Done => "marked done",
            Verb::Tend => "done again",
            Verb::Cancel => "cancelled",
            Verb::Reopen => "reopened",
            Verb::Confirm => "confirmed",
        }
    }

    #[must_use]
    pub(crate) const fn spelled(self) -> Spelled {
        match self {
            Verb::Done => Spelled::Here(Lifecycle::Completed),
            Verb::Tend => Spelled::Here(Lifecycle::Tended),
            Verb::Cancel => Spelled::Here(Lifecycle::Cancelled),
            Verb::Reopen => Spelled::Here(Lifecycle::Reopened),
            Verb::Confirm => Spelled::ByTheBox,
        }
    }

    /// Whether an Undo is offered once it is done: a confirmation trades actors, and the box
    /// refuses to undo a tending.
    #[must_use]
    pub(crate) const fn undoable(self) -> bool {
        match self {
            Verb::Done | Verb::Cancel | Verb::Reopen => true,
            Verb::Tend | Verb::Confirm => false,
        }
    }
}

#[must_use]
pub(crate) fn is_open(e: &Entry) -> bool {
    e.state == EntryState::Open
}

/// The act that finishes this round of it: a recurring todo is done again, not done.
#[must_use]
pub(crate) fn finish(e: &Entry) -> Verb {
    if e.recurring { Verb::Tend } else { Verb::Done }
}

/// Which acts apply, in the order offered.
#[must_use]
pub(crate) fn applicable(e: &Entry) -> Vec<Verb> {
    let mut acts = if is_open(e) {
        vec![finish(e), Verb::Cancel]
    } else {
        vec![Verb::Reopen]
    };
    if e.unconfirmed {
        acts.push(Verb::Confirm);
    }
    acts
}

/// One line of Typst source, only its whitespace collapsed.
#[must_use]
pub(crate) fn preview(body: &str) -> String {
    body.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Its title in words: the core's reading of its markup, never rendered; the id with no record.
#[must_use]
pub(crate) fn headline(e: &Entry) -> String {
    let text = e
        .authored
        .as_ref()
        .map(|a| preview(&a.text))
        .unwrap_or_default();
    if text.is_empty() {
        e.todo.clone()
    } else {
        text
    }
}

/// The constructor a record is drawn by, as its chip prints it.
#[must_use]
pub(crate) fn kind(a: &Authored) -> &str {
    match &a.block {
        Block::Decision => "decision",
        Block::Todo { name } => name,
    }
}

/// `2 of 5 done`, or nothing without a checklist.
#[must_use]
pub(crate) fn subtodos(e: &Entry) -> Option<String> {
    let subs = e.authored.as_ref().map_or(&[][..], |a| &a.subtodos[..]);
    (!subs.is_empty()).then(|| {
        format!(
            "{} of {} done",
            subs.iter().filter(|s| s.done).count(),
            subs.len()
        )
    })
}

/// Each register two writers moved at once, by name, with its concurrent writes.
#[must_use]
pub(crate) fn conflicts(e: &Entry) -> Vec<(&str, &[String])> {
    e.conflicts
        .iter()
        .filter(|(_, hashes)| hashes.len() > 1)
        .map(|(kind, hashes)| (kind.as_str(), hashes.as_slice()))
        .collect()
}

/// How a todo stands at the reading's instant, as every page draws it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Standing<'a> {
    Value(f64),
    Absent,
    /// On a loop: the Prodrome's sentence, which names the path and the revise that ends it.
    OnLoop(&'a str),
    /// Does not link: the Prodrome's sentence, which names each todo the set does not hold, each
    /// call that did not expand, and a term deeper than the bound.
    Unlinked(&'a str),
}

impl<'a> Standing<'a> {
    /// A row's standing from its wire value, loop and sentence; a row on a loop reads `∅`.
    #[must_use]
    pub(crate) fn of(
        value: Option<Fulfillment>,
        on_loop: Option<&'a Loop>,
        unlinked: &'a str,
    ) -> Standing<'a> {
        match (on_loop, value) {
            (Some(on_loop), _) => Standing::OnLoop(&on_loop.text),
            (None, Some(Fulfillment::Number(v))) => Standing::Value(v),
            (None, Some(Fulfillment::Absent(_))) => Standing::Absent,
            (None, None) => Standing::Unlinked(unlinked),
        }
    }

    #[must_use]
    pub(crate) fn of_entry(e: &'a Entry) -> Standing<'a> {
        Standing::of(e.value, e.on_loop.as_ref(), &e.unlinked)
    }

    #[must_use]
    pub(crate) fn of_neighbour(n: &'a Neighbour) -> Standing<'a> {
        Standing::of(n.value, n.on_loop.as_ref(), &n.unlinked)
    }
}

/// A standing in words: its percentage, `unpriced` for `∅`, or the Prodrome's sentence for a loop
/// or a function that does not link.
#[must_use]
pub(crate) fn worded(s: Standing<'_>) -> String {
    match s {
        Standing::Value(v) => pct(v),
        Standing::Absent => "unpriced".to_owned(),
        Standing::OnLoop(text) => text.to_owned(),
        Standing::Unlinked(why) => why.to_owned(),
    }
}

/// A standing as its pie with its number on hover, or a chip for one with no number; the chip of
/// a loop or of a function that does not link carries the Prodrome's sentence on hover.
#[must_use]
pub(crate) fn mark<M>(s: Standing<'_>) -> Node<M> {
    match s {
        Standing::Value(v) => view! { Span "mark" {Title => percent(v)} [pie(v)] },
        Standing::OnLoop(text) => {
            view! { Span "mark onloop" {Title => text} [chip("on a loop", "")] }
        }
        Standing::Unlinked(why) => {
            view! { Span "mark unlinked" {Role => "img", Title => why, AriaLabel => "no value"} }
        }
        Standing::Absent => view! { Span "mark" [chip(&worded(s), "")] },
    }
}

/// Its state as a chip: open plain, a closed one with its day.
#[must_use]
pub(crate) fn state_chip<M>(e: &Entry) -> Node<M> {
    let day = e.at.get(..10).unwrap_or_default();
    let closed = |word: &str| chip(format!("{word} {day}").trim_end(), "done");
    match e.state {
        EntryState::Open => chip("open", ""),
        EntryState::Completed => closed("completed"),
        EntryState::Cancelled => closed("cancelled"),
    }
}

/// The chips under a todo's title: its state, category, kind, provenance, conflicts and checklist.
#[must_use]
pub(crate) fn chips<M>(e: &Entry) -> Node<M> {
    let a = e.authored.as_ref();
    let category = a.map(|a| a.category.as_str()).filter(|c| !c.is_empty());
    view! { Div "cardmeta" [
        state_chip(e),
        category.map(|c| chip(c, "cat")),
        a.map(|a| chip(kind(a), "kind")),
        e.unconfirmed.then(|| chip("unconfirmed", "prov")),
        (!conflicts(e).is_empty()).then(|| chip("conflict", "prov")),
        subtodos(e).map(|s| chip(&s, "")),
    ] }
}

/// Its title: the box's block once the row carries the HTML, so one reading draws one list; else
/// its words, or the id with no record.
#[must_use]
pub(crate) fn title<M>(e: Option<&Entry>, id: &str) -> Node<M> {
    match e.and_then(|e| e.authored.as_ref().map(|a| (e, a))) {
        Some((e, a)) if !e.unconfirmed && a.rich.body.is_some() => {
            view! { Span "rowtitle" [a.rich.keys.body.as_deref().map(|k| viewtree::node::block(k, headline(e)))] }
        }
        Some((e, _)) => view! { Span "rowtitle assource" [headline(e)] },
        None => view! { Span "rowtitle" [id] },
    }
}

/// A trusted actor's markup as the box's block under `key`; with no key, its source as text.
#[must_use]
pub(crate) fn markup<M>(class: &str, key: Option<&str>, source: &str) -> Node<M> {
    match key {
        Some(key) => view! { Div {Class => class.to_owned()} [viewtree::node::block(key, source)] },
        None => view! { Div {Class => format!("{class} assource")} [source] },
    }
}

/// An act on a todo as any page asks it: an act, or its last event undone or redone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "verb")]
pub enum Acting {
    Verb(Verb),
    Undo,
    Redo,
}

/// Where an act stands: asked of the box, which prints its event, or of the replica, which
/// seals it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub enum Phase {
    Printed,
    Sealed(Seal),
}

/// A printed act's own event, or the parent's revision a subtodo carries after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub enum Seal {
    Event,
    Parent,
}

#[derive(Debug)]
pub(crate) enum Came<A> {
    /// The box printed it: these seal it.
    Seals(Vec<Effect<A>>),
    Taken,
    /// It was asked already and stands asked.
    Already,
    Refused(String),
}

/// The first step of an act on `todo`: spelled by the tab's core and sealed, or printed by
/// the box; `ask` names each phase's answer.
pub(crate) fn begin<A>(
    chain: &str,
    todo: &str,
    acting: Acting,
    note: String,
    ask: impl Fn(Phase) -> A,
) -> Effect<A> {
    let printed = |body| crate::authoring::author(ask(Phase::Printed), chain, body);
    match acting {
        Acting::Verb(verb) => match verb.spelled() {
            Spelled::Here(kind) => Effect::Act {
                ask: ask(Phase::Sealed(Seal::Event)),
                act: crate::runtime::Act::Lifecycle {
                    chain: chain.to_owned(),
                    todo: todo.to_owned(),
                    kind,
                    note,
                },
                secret: crate::runtime::Secret::None,
                told: crate::runtime::Told::Answered,
            },
            Spelled::ByTheBox => printed(suzatary_api::wire::Authoring::Confirm(
                suzatary_api::wire::ConfirmTodo {
                    todo: todo.to_owned(),
                    note,
                },
            )),
        },
        Acting::Undo => printed(suzatary_api::wire::Authoring::Undo(todo.to_owned())),
        Acting::Redo => printed(suzatary_api::wire::Authoring::Redo(todo.to_owned())),
    }
}

pub(crate) fn came<A>(
    chain: &str,
    phase: Phase,
    answer: crate::runtime::Answer,
    ask: impl Fn(Phase) -> A,
) -> Came<A> {
    use crate::runtime::{Outcome, Said, answered};
    match phase {
        Phase::Printed => {
            match crate::authoring::sealed(chain, answer, |_, seal| ask(Phase::Sealed(seal))) {
                Ok((_, seals)) => Came::Seals(seals),
                Err(words) => Came::Refused(words),
            }
        }
        Phase::Sealed(seal) => match answered::<Outcome>(answer) {
            Ok(Outcome::Already) => Came::Already,
            Ok(Outcome::Answered {
                answer: Said::Taken,
                ..
            }) if seal == Seal::Parent => Came::Already,
            Ok(Outcome::Answered {
                answer: Said::Taken,
                ..
            }) => Came::Taken,
            Ok(Outcome::Answered {
                answer: Said::Refused { e } | Said::Lost { e },
                ..
            })
            | Err(e) => Came::Refused(e),
        },
    }
}

/// An act on a todo at its phase, and the Undo offered after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "TodoAsk")]
pub enum Asked {
    Act {
        todo: String,
        acting: Acting,
        phase: Phase,
    },
    Undo {
        todo: String,
    },
}

impl Asked {
    /// The first step of `acting` on `todo`.
    pub(crate) fn begin(chain: &str, todo: &str, acting: Acting) -> Effect<Asked> {
        begin(chain, todo, acting, String::new(), |phase| Asked::Act {
            todo: todo.to_owned(),
            acting,
            phase,
        })
    }

    /// What follows the box's `answer` to this ask.
    pub(crate) fn answered(
        self,
        chain: &str,
        answer: crate::runtime::Answer,
    ) -> Vec<Effect<Asked>> {
        match self {
            Asked::Undo { todo } => vec![Asked::begin(chain, &todo, Acting::Undo)],
            Asked::Act {
                todo,
                acting,
                phase,
            } => {
                let next = |phase| Asked::Act {
                    todo: todo.clone(),
                    acting,
                    phase,
                };
                match came(chain, phase, answer, next) {
                    Came::Seals(seals) => seals,
                    Came::Taken => said(acting, Asked::Undo { todo }),
                    Came::Already => Vec::new(),
                    Came::Refused(words) => vec![Effect::Toast { words }],
                }
            }
        }
    }
}

/// An act that can be undone offers its Undo as `undo`; an undo or a redo says nothing.
pub(crate) fn said<A>(acting: Acting, undo: A) -> Vec<Effect<A>> {
    match acting {
        Acting::Verb(v) if v.undoable() => vec![Effect::Offer {
            words: v.said().to_owned(),
            label: "Undo".to_owned(),
            ask: undo,
        }],
        Acting::Verb(v) => vec![Effect::Toast {
            words: v.said().to_owned(),
        }],
        Acting::Undo | Acting::Redo => Vec::new(),
    }
}
