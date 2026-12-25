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
use crate::runtime::{AppEffect, Effect, Gate, Kept, Lifecycle, pressed};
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

    #[must_use]
    pub(crate) const fn past(self) -> &'static str {
        match self {
            Verb::Done => "Done",
            Verb::Tend => "Did it",
            Verb::Cancel => "Cancelled",
            Verb::Reopen => "Reopened",
            Verb::Confirm => "Confirmed",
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

/// The acts every page offers for `e`: none unless this login writes.
#[must_use]
pub(crate) fn offered(e: &Entry, gate: Gate) -> Vec<Verb> {
    match gate {
        Gate::Writes => applicable(e),
        Gate::Reads | Gate::Views => Vec::new(),
    }
}

/// The buttons of `offered`, `extra` beside each verb's class.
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

/// Starts `verb` on `e`, or says in a toast that the todo no longer takes it.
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
        return vec![Asked::begin(
            chain,
            &e.todo,
            Acting::Verb(verb),
            headline(e),
            wrap,
        )];
    }
    let state = match e.state {
        EntryState::Open => "open",
        EntryState::Completed => "completed",
        EntryState::Cancelled => "cancelled",
    };
    vec![Effect::Toast {
        words: format!(
            "“{}” is {state}, so there is nothing to {}",
            headline(e),
            verb.nothing_to()
        ),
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

/// A field of a record as a person calls it, from the name a change prints; a line of calibration
/// already names its part in words.
#[must_use]
pub(crate) fn field_word(field: &str) -> &str {
    match field {
        "body" => "title",
        "spec" | "priority" => "price",
        "rationale" => "the reason given",
        "waiting_on" => "waiting on",
        "moves" => "what it does for goals",
        "subtodos" => "checklist",
        said => said,
    }
}

/// What an event did to a todo, in words, from the kind the event prints.
#[must_use]
pub(crate) fn event_word(kind: &str) -> &str {
    match kind {
        "Created" => "Added",
        "Tended" => "Done once",
        "Authored" => "Words written",
        "SpecRevised" => "Price changed",
        "EffectsRevised" => "Goals it helps changed",
        "EntryRevised" => "A note changed",
        said => said,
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

    /// What a page says of it. None where there is nothing to say: a closed todo has no price, and
    /// no todo is called unpriced before the prices are read. A loop, or a function that does not
    /// link, is said of a closed todo too.
    #[must_use]
    pub(crate) fn said(self, state: EntryState, prices: Read) -> Option<Standing<'a>> {
        match (self, state, prices) {
            (
                Standing::Value(_) | Standing::Absent,
                EntryState::Completed | EntryState::Cancelled,
                _,
            )
            | (Standing::Absent, EntryState::Open, Read::NotYet) => None,
            (Standing::Value(_), EntryState::Open, _)
            | (Standing::Absent, EntryState::Open, Read::Done)
            | (Standing::NotYet(_) | Standing::OnLoop(_) | Standing::Unlinked(_), _, _) => {
                Some(self)
            }
        }
    }
}

/// Whether the prices of a todo's chain are read, which says what an absent number means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Read {
    NotYet,
    Done,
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

/// The chips under a todo's title: its state, that it is a decision, provenance, conflicts and
/// checklist.
#[must_use]
pub(crate) fn chips<M>(e: &Entry) -> Node<M> {
    let decided = |a: &Authored| match &a.block {
        Block::Decision => Some(chip("decision", "kind")),
        Block::Todo { .. } => None,
    };
    view! { Div "cardmeta" [
        state_chip(e),
        e.authored.as_ref().and_then(decided),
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

/// What stands before the todo that waits on this one and gives it its place in the list.
pub(crate) const NEEDED_FIRST: &str = "needed first for: ";

/// What stands before the goals a todo helps.
pub(crate) const HELPS: &str = "helps: ";

/// `said`, then each todo of `ids` by its title. Each title stands on a line of its own, so two
/// titles that begin alike are told apart, and the layout shortens each one on its line.
pub(crate) fn naming<M>(said: &str, ids: &[String], titled: &dyn Fn(&str) -> String) -> Node<M> {
    let lines: Vec<Node<M>> = ids
        .iter()
        .map(|id| view! { Span "rowmove" {Title => titled(id)} [titled(id)] })
        .collect();
    view! { Span "rowmoves" [
        view! { Span "rowsaid" [said.to_owned()] },
        (!lines.is_empty()).then(|| view! { Span "rowmovelist" [lines] }),
    ] }
}

/// What doing a listed action helps, said by the titles `titled` gives the todos it names: the
/// goals it helps, the todo whose price it takes, or that it helps none.
pub(crate) fn moving<M>(listed: &Listed, titled: &dyn Fn(&str) -> String) -> Node<M> {
    match listed {
        Listed::Priced { moves, .. } | Listed::Missed { moves } => match moves.as_slice() {
            [] => moving(&Listed::Unpriced, titled),
            moved => naming(HELPS, moved, titled),
        },
        Listed::Raised { by, .. } => naming(NEEDED_FIRST, std::slice::from_ref(by), titled),
        Listed::Unpriced => naming("helps no goal yet", &[], titled),
    }
}

/// Its title: the box's block once the row carries the HTML, so one reading draws one list; else
/// its words, or the id with no record.
#[must_use]
pub(crate) fn title<M>(e: Option<&Entry>, id: &str) -> Node<M> {
    match e.and_then(|e| e.authored.as_ref().map(|a| (e, a))) {
        Some((e, a)) => match a.rich.body.drawn().filter(|_| !e.unconfirmed) {
            Some((k, _)) => view! { Span "rowtitle" [viewtree::node::block(k, headline(e))] },
            None => view! { Span "rowtitle assource" [headline(e)] },
        },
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Acting {
    Verb(Verb),
    Undo(Verb),
    UndoLast,
    Redo,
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
        Acting::Undo(_) | Acting::UndoLast => Act::Revise {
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

/// Where an act puts its todo at the tap, before the box answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Goes {
    /// Into the pile of what was settled, said as `said`.
    Pile { said: &'static str },
    /// Out of the pile and back on the open list.
    List,
    /// Nowhere: the todo stays where the reading puts it.
    Stays,
}

impl Acting {
    pub(crate) const fn goes(self) -> Goes {
        match self {
            Acting::Verb(Verb::Done) => Goes::Pile { said: "done" },
            Acting::Verb(Verb::Tend) => Goes::Pile { said: "did it" },
            Acting::Verb(Verb::Cancel) => Goes::Pile { said: "cancelled" },
            Acting::Verb(Verb::Reopen) | Acting::Undo(Verb::Done | Verb::Cancel) => Goes::List,
            Acting::Verb(Verb::Confirm)
            | Acting::Undo(Verb::Tend | Verb::Reopen | Verb::Confirm)
            | Acting::UndoLast
            | Acting::Redo => Goes::Stays,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Asked {
    Act {
        todo: String,
        acting: Acting,
        title: String,
    },
    Undo {
        todo: String,
        of: Verb,
        title: String,
    },
}

viewtree::kinded!(Asked: Act, Undo);

impl Asked {
    /// The first step of `acting` on `todo`.
    pub(crate) fn begin<A>(
        chain: &str,
        todo: &str,
        acting: Acting,
        title: String,
        wrap: impl FnOnce(Asked) -> A,
    ) -> Effect<A> {
        let asked = Asked::Act {
            todo: todo.to_owned(),
            acting,
            title,
        };
        begin(chain, todo, acting, String::new(), wrap(asked))
    }

    /// What follows the box's `answer` to this ask.
    pub(crate) fn answered<A>(
        self,
        chain: &str,
        answer: viewtree::Answer,
        wrap: impl Fn(Asked) -> A,
    ) -> Vec<Effect<A>> {
        match self {
            Asked::Undo { todo, of, title } if pressed(&answer) => {
                vec![Asked::begin(chain, &todo, Acting::Undo(of), title, wrap)]
            }
            Asked::Undo { .. } => Vec::new(),
            Asked::Act {
                todo,
                acting,
                title,
            } => match answered::<Kept>(answer) {
                Ok(Kept {}) => said(acting, &title, |of| {
                    wrap(Asked::Undo {
                        todo,
                        of,
                        title: title.clone(),
                    })
                }),
                Err(words) => vec![Effect::Toast {
                    words,
                    kind: ToastKind::Error,
                }],
            },
        }
    }
}

/// How long an act that can be undone offers its Undo.
const UNDO_WINDOW_MS: u64 = 8000;

/// The notice of an act: what was done to which todo, with an Undo where one works.
pub(crate) fn said<A>(acting: Acting, title: &str, undo: impl FnOnce(Verb) -> A) -> Vec<Effect<A>> {
    let words = |said: &str| format!("{said}: {title}");
    match acting {
        Acting::Verb(v) if v.undoable() => vec![Effect::Other(AppEffect::Undoable {
            words: words(v.past()),
            lasts_ms: UNDO_WINDOW_MS,
            ask: undo(v),
        })],
        Acting::Verb(v) => vec![Effect::Toast {
            words: words(v.past()),
            kind: ToastKind::Info,
        }],
        Acting::Undo(_) => vec![Effect::Toast {
            words: words("Undid"),
            kind: ToastKind::Info,
        }],
        Acting::UndoLast => vec![Effect::Toast {
            words: "undid the previous act".to_owned(),
            kind: ToastKind::Info,
        }],
        Acting::Redo => vec![Effect::Toast {
            words: "redid the previous act".to_owned(),
            kind: ToastKind::Info,
        }],
    }
}

/// How many entries stand in view before the rest fold into a disclosure.
const IN_VIEW: usize = 3;

/// The entries a group's heading on the list draws: [`reaching_from`] over the ones `todo` holds
/// itself, so no line names another holder.
#[must_use]
pub(crate) fn reaching<M: Clone + 'static>(
    held: &[Reaching],
    todo: &str,
    rest: Fold,
    id: &str,
    flip: M,
) -> Option<Node<M>> {
    reaching_from(held, todo, &str::to_owned, rest, id, flip)
}

/// The entries that reach `todo`, nearest first: each one's kind, the group or situation that
/// holds it by the title `titled` gives it (left out where `todo` holds it), a mark for each
/// candidate of a conflict, and its words as text. The entries past [`IN_VIEW`] sit in a
/// disclosure that `flip` toggles.
#[must_use]
pub(crate) fn reaching_from<M: Clone + 'static>(
    held: &[Reaching],
    todo: &str,
    titled: &dyn Fn(&str) -> String,
    rest: Fold,
    id: &str,
    flip: M,
) -> Option<Node<M>> {
    let (shown, folded) = held.split_at(IN_VIEW.min(held.len()));
    let list = |entries: &[Reaching]| {
        view! { Ul "rationale" [entries.iter().map(|r| entry_line(r, todo, titled)).collect::<Vec<_>>()] }
    };
    (!held.is_empty()).then(|| {
        view! { Div "entries" [
            list(shown),
            (!folded.is_empty()).then(|| Disclosure::new(format!("{} more", folded.len()), rest, id.to_owned()).drawn("", flip, || vec![list(folded)])),
        ] }
    })
}

fn entry_line<M>(r: &Reaching, todo: &str, titled: &dyn Fn(&str) -> String) -> Node<M> {
    let kind = match r.kind {
        EntryKind::Note => "note",
        EntryKind::Decision => "decision",
        EntryKind::Rule => "rule",
    };
    view! { Li [
        chip(kind, "kind"),
        (r.ancestor != todo).then(|| view! { A "chip cat" {Href => Place::Todo(&r.ancestor).href()} [titled(&r.ancestor)] }),
        match r.standing {
            EntryStanding::Conflict => Some(chip("conflict", "prov")),
            EntryStanding::InForce => None,
        },
        suzatary_base::escape::markup_text(&r.words),
    ] }
}
