//! What every page says of a todo: its acts, its title, its number and its chips.

use components::{Disclosure, Fold};
use prosopon::ToastKind;
use suzatary_base::spelling::clip;
use suzatary_record::context::{EntryStanding, Kind as EntryKind, Reaching};
use suzatary_todo::wire::todo::{
    Authored, Block, Entry, EntryState, FieldDrawing, Fulfillment, Loop, Neighbour,
};
use viewtree::Attr::{Class, Href};
use viewtree::kit::button;
use viewtree::{Node, view};

use crate::chrome::{chip, pct};
use crate::places::Place;
use crate::runtime::{AppEffect, Effect, Gate, Kept, Lifecycle, When, Written, pressed};
use prosopon::answered;

/// An act on a todo: a lifecycle event this tab's core spells, or a confirmation the box prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Verb {
    Done,
    Tend,
    /// Nobody will do it: a goal it holds down keeps its level.
    Cancel,
    /// Nobody needs it any more: a goal it holds down rises as if it were done.
    Moot,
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

/// The way back from an act.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Back {
    /// A later act undoes it.
    Act,
    /// Nothing undoes it once it is written, so the device keeps it `ms` first and lets it go within them.
    Held {
        ms: u32,
    },
    Never,
}

impl Verb {
    #[must_use]
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Verb::Done => "Done",
            Verb::Tend => "Did it",
            Verb::Cancel => "Cancel",
            Verb::Moot => "Not needed",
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
            Verb::Moot => "act act-moot",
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
            Verb::Moot => "Not needed",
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
            Verb::Moot => Spelled::Lifecycle(Lifecycle::Moot),
            Verb::Reopen => Spelled::Lifecycle(Lifecycle::Reopened),
            Verb::Confirm => Spelled::Confirm,
        }
    }

    /// The way back from it: a confirmation trades actors, and the box refuses to undo a tending.
    #[must_use]
    pub(crate) const fn back(self) -> Back {
        match self {
            Verb::Done | Verb::Cancel | Verb::Moot | Verb::Reopen => Back::Act,
            Verb::Tend => Back::Held { ms: 5_000 },
            Verb::Confirm => Back::Never,
        }
    }

    const ALL: [Verb; 6] = [
        Verb::Done,
        Verb::Tend,
        Verb::Cancel,
        Verb::Moot,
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
            Verb::Moot => "moot",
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
            Verb::Cancel | Verb::Moot => "cancel",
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
        // Only where it holds a goal down do the two ways to close it undone differ.
        let moot = (!e.moves.is_empty()).then_some(Verb::Moot);
        [finish(e), Verb::Cancel].into_iter().chain(moot).collect()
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
            When::Now,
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

/// The words of a body the store has not read yet; its source where it holds none.
#[must_use]
pub(crate) fn title_of(body: &str) -> String {
    let text = suzatary_base::escape::markup_text(body);
    if text.is_empty() { preview(body) } else { text }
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
        "CostRevised" => "What it does for a goal changed",
        "GoalRead" => "Level set",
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
            | (Standing::OnLoop(_) | Standing::Unlinked(_), _, _) => Some(self),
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

/// What stands before the todo that waits on this one and gives it its place in the list.
pub(crate) const NEEDED_FIRST: &str = "needed first for: ";

/// The name a row places a text's block under: the block shows the words until its HTML is held.
pub(crate) fn place(d: &FieldDrawing) -> Option<&str> {
    match d {
        FieldDrawing::Awaited { name } | FieldDrawing::Drawn { name, .. } => Some(name),
        FieldDrawing::Source | FieldDrawing::Failed { .. } => None,
    }
}

/// Its title: the box's block under its name, else its words, or the id with no record.
#[must_use]
pub(crate) fn title<M>(e: Option<&Entry>, id: &str) -> Node<M> {
    match e.and_then(|e| e.authored.as_ref().map(|a| (e, a))) {
        Some((e, a)) => match place(&a.rich.body).filter(|_| !e.unconfirmed) {
            Some(k) => view! { Span "rowtitle" [viewtree::node::block(k, headline(e))] },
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
pub(crate) fn begin<A>(
    chain: &str,
    todo: &str,
    acting: Acting,
    when: When,
    note: String,
    ask: A,
) -> Effect<A> {
    use crate::runtime::{Act, Revision, TodoWrite};
    let todo = todo.to_owned();
    let write = match acting {
        Acting::Verb(verb) => match verb.spelled() {
            Spelled::Lifecycle(kind) => TodoWrite::Lifecycle { todo, kind, note },
            Spelled::Confirm => TodoWrite::Revise {
                todo,
                how: Revision::Confirm { note },
            },
        },
        Acting::Undo(_) | Acting::UndoLast => TodoWrite::Revise {
            todo,
            how: Revision::Undo,
        },
        Acting::Redo => TodoWrite::Revise {
            todo,
            how: Revision::Redo,
        },
    };
    let chain = chain.to_owned();
    let hold_ms = acting.hold_ms();
    crate::runtime::act(
        ask,
        Act::Write {
            chain,
            when,
            write,
            hold_ms,
        },
    )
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
    /// How long the device keeps it before it is written.
    pub(crate) const fn hold_ms(self) -> u32 {
        match self {
            Acting::Verb(verb) => match verb.back() {
                Back::Held { ms } => ms,
                Back::Act | Back::Never => 0,
            },
            Acting::Undo(_) | Acting::UndoLast | Acting::Redo => 0,
        }
    }

    pub(crate) const fn goes(self) -> Goes {
        match self {
            Acting::Verb(Verb::Done) => Goes::Pile { said: "Done" },
            Acting::Verb(Verb::Tend) => Goes::Pile { said: "Did it" },
            Acting::Verb(Verb::Cancel) => Goes::Pile { said: "Cancelled" },
            Acting::Verb(Verb::Moot) => Goes::Pile { said: "Not needed" },
            Acting::Verb(Verb::Reopen) | Acting::Undo(Verb::Done | Verb::Cancel | Verb::Moot) => {
                Goes::List
            }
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
        of: Undone,
        title: String,
    },
    /// A kept act is let go.
    LetGo,
}

viewtree::kinded!(Asked: Act, Undo, LetGo);

/// What an Undo does to the act it stands beside.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Undone {
    /// A later act takes the verb back.
    By(Verb),
    /// The device lets the act go, which it keeps under `row` and has not written.
    LetGo { row: String },
}

impl Asked {
    /// The first step of `acting` on `todo`.
    pub(crate) fn begin<A>(
        chain: &str,
        todo: &str,
        acting: Acting,
        when: When,
        title: String,
        wrap: impl FnOnce(Asked) -> A,
    ) -> Effect<A> {
        let asked = Asked::Act {
            todo: todo.to_owned(),
            acting,
            title,
        };
        begin(chain, todo, acting, when, String::new(), wrap(asked))
    }

    /// What follows the box's `answer` to this ask.
    pub(crate) fn answered<A>(
        self,
        chain: &str,
        answer: viewtree::Answer,
        wrap: impl Fn(Asked) -> A,
    ) -> Vec<Effect<A>> {
        match self {
            Asked::Undo { todo, of, title } if pressed(&answer) => vec![match of {
                Undone::By(verb) => {
                    Asked::begin(chain, &todo, Acting::Undo(verb), When::Now, title, wrap)
                }
                Undone::LetGo { row } => let_go(row, wrap(Asked::LetGo)),
            }],
            Asked::Undo { .. } => Vec::new(),
            Asked::LetGo => let_go_answered(answer),
            Asked::Act {
                todo,
                acting,
                title,
            } => match answered::<Written>(answer) {
                Ok(Written { row, .. }) => said(acting, &title, row, |of| {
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

/// The act the device keeps under `row` is dropped, unless it is written by now; answered as `ask`.
pub(crate) fn let_go<A>(row: String, ask: A) -> Effect<A> {
    crate::runtime::act(ask, crate::runtime::Act::LetGoRow { row })
}

/// A drop says nothing, since the todo stands where it was; one that failed says why.
pub(crate) fn let_go_answered<A>(answer: viewtree::Answer) -> Vec<Effect<A>> {
    answered::<Kept>(answer)
        .err()
        .map(|words| Effect::Toast {
            words,
            kind: ToastKind::Error,
        })
        .into_iter()
        .collect()
}

/// How long the notice of an act that a later act undoes offers it.
const UNDO_WINDOW_MS: u64 = 8000;

/// The characters of a title that a notice shows, so that it stays a line or two and covers little of the list.
const TITLE_SHOWN: usize = 40;

/// A title cut to what a notice shows.
pub(crate) fn clipped(title: &str) -> String {
    match clip(title, TITLE_SHOWN) {
        (cut, true) => format!("{}…", cut.trim_end()),
        (whole, false) => whole,
    }
}

/// A notice that says `what` of the todo titled `title`.
pub(crate) fn notice_of(what: &str, title: &str) -> String {
    format!("{what}: {}", clipped(title))
}

/// The notice of an act the device keeps under `row`: what was done to which todo, with an Undo for as long as one works.
pub(crate) fn said<A>(
    acting: Acting,
    title: &str,
    row: String,
    undo: impl FnOnce(Undone) -> A,
) -> Vec<Effect<A>> {
    let words = |said: &str| notice_of(said, title);
    match acting {
        Acting::Verb(v) => {
            let words = words(v.past());
            let (lasts_ms, of) = match v.back() {
                Back::Act => (UNDO_WINDOW_MS, Undone::By(v)),
                Back::Held { ms } => (u64::from(ms), Undone::LetGo { row }),
                Back::Never => {
                    return vec![Effect::Toast {
                        words,
                        kind: ToastKind::Info,
                    }];
                }
            };
            vec![Effect::Other(AppEffect::Undoable {
                words,
                lasts_ms,
                ask: undo(of),
            })]
        }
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
