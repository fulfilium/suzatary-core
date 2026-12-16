//! What every page says of a todo: its acts, its title, its number and its chips.

use components::{Disclosure, Fold};
use prosopon::ToastKind;
use suzatary_record::context::{EntryStanding, Kind as EntryKind, Reaching};
use suzatary_todo::wire::todo::{Authored, Block, Entry, EntryState, Fulfillment, Loop, Neighbour};
use viewtree::Attr::{Class, Href, Title};
use viewtree::kit::button;
use viewtree::{Node, view};

use crate::chrome::{chip, pct};
use crate::needs::Listed;
use crate::places::Place;
use crate::runtime::{AppEffect, Effect, Gate, Kept, Lifecycle};
use prosopon::answered;
use suzatary_todo::shown::gain;

/// An act on a todo: a lifecycle event this tab's core spells, or a confirmation the box prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Verb {
    Done,
    Tend,
    Cancel,
    Reopen,
    /// Take an unconfirmed record as this login's own.
    Confirm,
}

/// The event an act spells in the tab: a lifecycle event, or the confirmation of a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spelled {
    Lifecycle(Lifecycle),
    Confirm,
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
            Verb::Done => Spelled::Lifecycle(Lifecycle::Completed),
            Verb::Tend => Spelled::Lifecycle(Lifecycle::Tended),
            Verb::Cancel => Spelled::Lifecycle(Lifecycle::Cancelled),
            Verb::Reopen => Spelled::Lifecycle(Lifecycle::Reopened),
            Verb::Confirm => Spelled::Confirm,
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

    const ALL: [Verb; 5] = [
        Verb::Done,
        Verb::Tend,
        Verb::Cancel,
        Verb::Reopen,
        Verb::Confirm,
    ];

    /// Its word in a Typst control's intent.
    #[must_use]
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Verb::Done => "done",
            Verb::Tend => "tend",
            Verb::Cancel => "cancel",
            Verb::Reopen => "reopen",
            Verb::Confirm => "confirm",
        }
    }

    #[must_use]
    pub(crate) fn of_word(word: &str) -> Option<Verb> {
        Verb::ALL.into_iter().find(|v| v.word() == word)
    }

    /// What an Undo says it reversed. A tending and a confirmation offer no Undo, so those two
    /// never reach it from a toast.
    #[must_use]
    pub(crate) const fn undone(self) -> &'static str {
        match self {
            Verb::Done => "undid completion",
            Verb::Cancel => "undid cancellation",
            Verb::Reopen => "undid reopening",
            Verb::Tend | Verb::Confirm => "undid the previous act",
        }
    }

    /// What there is nothing of to do when the todo is not in a state that takes it.
    const fn nothing_to(self) -> &'static str {
        match self {
            Verb::Done => "complete",
            Verb::Tend => "do again",
            Verb::Cancel => "cancel",
            Verb::Reopen => "reopen",
            Verb::Confirm => "confirm",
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

/// The acts every page offers for `e`: the applicable ones to a login that writes, else none.
#[must_use]
pub(crate) fn offered(e: &Entry, gate: Gate) -> Vec<Verb> {
    match gate {
        Gate::Writes => applicable(e),
        Gate::Reads | Gate::Views => Vec::new(),
    }
}

/// The buttons of `offered`, each of its verb's class and label with `extra` beside the class.
pub(crate) fn acts<M>(
    e: &Entry,
    gate: Gate,
    extra: &str,
    press: impl Fn(Verb) -> M,
) -> Vec<Node<M>> {
    offered(e, gate)
        .into_iter()
        .map(|v| {
            button(
                format!("{} {extra}", v.class()).trim_end(),
                v.label(),
                press(v),
            )
        })
        .collect()
}

/// The start of `verb` on `e` for every page that holds no note: its ask is `wrap` of the
/// answer's [`Asked`]. A todo in a state that no longer takes the act says so in a toast, and a
/// login that does not write starts nothing.
pub(crate) fn press<A>(
    chain: &str,
    e: &Entry,
    gate: Gate,
    verb: Verb,
    wrap: impl FnOnce(Asked) -> A,
) -> Vec<Effect<A>> {
    if gate != Gate::Writes {
        return Vec::new();
    }
    if applicable(e).contains(&verb) {
        return vec![Asked::begin(chain, &e.todo, Acting::Verb(verb), wrap)];
    }
    let state = match e.state {
        EntryState::Open => "open",
        EntryState::Completed => "completed",
        EntryState::Cancelled => "cancelled",
    };
    vec![Effect::Toast {
        words: format!("{} is {state} — nothing to {}", e.todo, verb.nothing_to()),
        kind: ToastKind::Error,
    }]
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
    /// A todo of a chain this device does not hold yet: the chain's name.
    NotYet(&'a str),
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
        Standing::NotYet(_) => "not yet priced".to_owned(),
        Standing::OnLoop(text) => text.to_owned(),
        Standing::Unlinked(why) => why.to_owned(),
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

/// The chips under a todo's title: its state, kind, provenance, conflicts and checklist.
#[must_use]
pub(crate) fn chips<M>(e: &Entry) -> Node<M> {
    let a = e.authored.as_ref();
    view! { Div "cardmeta" [
        state_chip(e),
        a.map(|a| chip(kind(a), "kind")),
        e.unconfirmed.then(|| chip("unconfirmed", "prov")),
        (!conflicts(e).is_empty()).then(|| chip("conflict", "prov")),
        subtodos(e).map(|s| chip(&s, "")),
    ] }
}

/// A listed action's number as the list prints it, the gain of doing it, and what it means.
pub(crate) fn gained(listed: &Listed) -> (String, &'static str) {
    match listed {
        Listed::Priced { price, .. } | Listed::Raised { price, .. } => {
            (gain(*price), "What doing it gains.")
        }
        Listed::Missed { .. } => ("missed".to_owned(), "Its deadline has passed."),
        Listed::Unpriced => ("—".to_owned(), "No gain: it moves no situation."),
    }
}

/// What doing a listed action moves, said by the titles `titled` gives the todos it names: the
/// situations it moves, the todo whose price it takes, or that it moves none. Each title stands
/// on a line of its own, so two titles that begin alike are told apart, and the layout shortens
/// each one on its line.
pub(crate) fn moving<M>(listed: &Listed, titled: &dyn Fn(&str) -> String) -> Node<M> {
    let named = |said: &str, ids: &[String]| {
        let lines: Vec<Node<M>> = ids
            .iter()
            .map(|id| view! { Span "rowmove" {Title => titled(id)} [titled(id)] })
            .collect();
        view! { Span "rowmoves" [
            view! { Span "rowsaid" [said.to_owned()] },
            (!lines.is_empty()).then(|| view! { Span "rowmovelist" [lines] }),
        ] }
    };
    match listed {
        Listed::Priced { moves, .. } | Listed::Missed { moves } => named("moves ", moves),
        Listed::Raised { by, .. } => named("raised by ", std::slice::from_ref(by)),
        Listed::Unpriced => named("moves no situation", &[]),
    }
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Acting {
    Verb(Verb),
    Undo(Undoing),
    Redo,
}

/// What an undo reverses, as far as the page that asks it knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Undoing {
    /// The act the toast offered the Undo for.
    Act(Verb),
    /// The todo's last event, whatever it was: the key's undo.
    Last,
}

impl Undoing {
    const fn said(self) -> &'static str {
        match self {
            Undoing::Act(v) => v.undone(),
            Undoing::Last => "undid the previous act",
        }
    }
}

/// An act on `todo`, answered as `ask`.
pub(crate) fn begin<A>(chain: &str, todo: &str, acting: Acting, note: String, ask: A) -> Effect<A> {
    use crate::runtime::{Act, Revision};
    let chain = chain.to_owned();
    let todo = todo.to_owned();
    let act = match acting {
        Acting::Verb(verb) => match verb.spelled() {
            Spelled::Lifecycle(kind) => Act::Lifecycle {
                chain,
                todo,
                kind,
                note,
            },
            Spelled::Confirm => Act::Revise {
                chain,
                todo,
                how: Revision::Confirm { note },
            },
        },
        Acting::Undo(_) => Act::Revise {
            chain,
            todo,
            how: Revision::Undo,
        },
        Acting::Redo => Act::Revise {
            chain,
            todo,
            how: Revision::Redo,
        },
    };
    Effect::Other(AppEffect::Act {
        ask,
        act,
        secret: crate::runtime::Secret::None,
    })
}

/// An act on a todo, and the Undo offered after it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Asked {
    Act {
        todo: String,
        acting: Acting,
    },
    /// The Undo of `of`, offered after it.
    Undo {
        todo: String,
        of: Verb,
    },
}

viewtree::kinded!(Asked: Act, Undo);

impl Asked {
    /// The first step of `acting` on `todo`, for a page whose ask holds an [`Asked`].
    pub(crate) fn begin<A>(
        chain: &str,
        todo: &str,
        acting: Acting,
        wrap: impl FnOnce(Asked) -> A,
    ) -> Effect<A> {
        let asked = Asked::Act {
            todo: todo.to_owned(),
            acting,
        };
        begin(chain, todo, acting, String::new(), wrap(asked))
    }

    /// What follows the box's `answer` to this ask, its effects asked as `wrap` of an [`Asked`].
    pub(crate) fn answered<A>(
        self,
        chain: &str,
        answer: viewtree::Answer,
        wrap: impl Fn(Asked) -> A,
    ) -> Vec<Effect<A>> {
        match self {
            Asked::Undo { todo, of } => vec![Asked::begin(
                chain,
                &todo,
                Acting::Undo(Undoing::Act(of)),
                wrap,
            )],
            Asked::Act { todo, acting } => match answered::<Kept>(answer) {
                Ok(Kept {}) => said(acting, |of| wrap(Asked::Undo { todo, of })),
                Err(words) => vec![Effect::Toast {
                    words,
                    kind: ToastKind::Error,
                }],
            },
        }
    }
}

/// An act that can be undone offers its Undo as `undo` of its verb; any other says what it did.
pub(crate) fn said<A>(acting: Acting, undo: impl FnOnce(Verb) -> A) -> Vec<Effect<A>> {
    let toast = |words: &str| {
        vec![Effect::Toast {
            words: words.to_owned(),
            kind: ToastKind::Info,
        }]
    };
    match acting {
        Acting::Verb(v) if v.undoable() => vec![Effect::Offer {
            words: v.said().to_owned(),
            label: "Undo".to_owned(),
            ask: undo(v),
        }],
        Acting::Verb(v) => toast(v.said()),
        Acting::Undo(undoing) => toast(undoing.said()),
        Acting::Redo => toast("redid the previous act"),
    }
}

/// How many entries stand in view before the rest fold into a disclosure.
const IN_VIEW: usize = 3;

/// The entries that reach `todo`, nearest first: each one's kind, the group or situation that
/// holds it (left out where `todo` holds it), a mark for each candidate of a conflict, and its
/// words as text. The entries past [`IN_VIEW`] sit in a disclosure that `flip` toggles.
#[must_use]
pub(crate) fn reaching<M: Clone + 'static>(
    held: &[Reaching],
    todo: &str,
    rest: Fold,
    id: &str,
    flip: M,
) -> Option<Node<M>> {
    let (shown, folded) = held.split_at(IN_VIEW.min(held.len()));
    let list = |entries: &[Reaching]| {
        view! { Ul "rationale" [entries.iter().map(|r| entry_line(r, todo)).collect::<Vec<_>>()] }
    };
    (!held.is_empty()).then(|| {
        view! { Div "entries" [
            list(shown),
            (!folded.is_empty()).then(|| Disclosure::new(format!("{} more", folded.len()), rest, id.to_owned()).drawn("", flip, || vec![list(folded)])),
        ] }
    })
}

fn entry_line<M>(r: &Reaching, todo: &str) -> Node<M> {
    let kind = match r.kind {
        EntryKind::Note => "note",
        EntryKind::Decision => "decision",
        EntryKind::Rule => "rule",
    };
    view! { Li [
        chip(kind, "kind"),
        (r.ancestor != todo).then(|| view! { A "chip cat" {Href => Place::Todo(&r.ancestor).href()} [r.ancestor.as_str()] }),
        match r.standing {
            EntryStanding::Conflict => Some(chip("conflict", "prov")),
            EntryStanding::InForce => None,
        },
        suzatary_base::escape::markup_text(&r.words),
    ] }
}
