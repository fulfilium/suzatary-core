//! Undo and redo. The chain never rewrites, so each is a new act: the events that give every
//! register of the last act on a todo the value it had before that act.
//!
//! An act on a goal and the todos that hold it down is several events at one instant, by one writer,
//! with one note. It is undone whole: half of it would leave a level that nobody said.

use std::collections::BTreeSet;

use prodrome_dag::policy::Policy;
use prodrome_data::event::{Hash, TodoId};
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl;
use prodrome_term::term::Term;
use prodrome_todo::event::{
    CostRevised, EventKind, Left, Over, mk_cancelled, mk_completed, mk_cost_revised, mk_goal_read,
    mk_reopened, mk_spec_revised,
};
use prodrome_todo::payload::Payload as _;
use suzatary_base::capability::Datetime;
use suzatary_base::refusal::{Refusal, shown};
use suzatary_record::record::{Authored, Node, Sides, TodoEvent, authored_of};

use crate::authoring::respecified;
use crate::view::{note_of, stream_of};

/// The note of the events that move a store to a new form. An undo of the store's own move would
/// write the levels of a form that no reader has.
pub const STORE_MOVED: &str = "store moved: what each open todo leaves of its goals";

/// What an undo or a redo reverses, as its note spells it: `undo of <hash>` or `redo of <hash>`,
/// printed by [`Reversal::note`] alone and read back by [`Reversal::of_note`] alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reversal {
    Undo {
        of: Hash,
    },
    /// The object an undo undid, again: the undo named.
    Redo {
        of: Hash,
    },
}

impl Reversal {
    const UNDO: &'static str = "undo of ";
    const REDO: &'static str = "redo of ";

    #[must_use]
    pub fn note(&self) -> String {
        match self {
            Self::Undo { of } => format!("{}{}", Self::UNDO, of),
            Self::Redo { of } => format!("{}{}", Self::REDO, of),
        }
    }

    #[must_use]
    pub fn of_note(note: &str) -> Option<Self> {
        if let Some(of) = note.strip_prefix(Self::UNDO) {
            return Hash::new(of).ok().map(|of| Self::Undo { of });
        }
        let of = note.strip_prefix(Self::REDO)?;
        Hash::new(of).ok().map(|of| Self::Redo { of })
    }
}

/// What a write of the spec register says: the spec, and for a level read beside the todos that
/// hold the goal down, what each of them left.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stated {
    pub(crate) spec: Term,
    pub(crate) over: Option<Over>,
}

impl Stated {
    pub(crate) fn of(event: &TodoEvent) -> Option<Self> {
        match &event.kind {
            EventKind::Authored(record) => record.spec().map(|spec| Self {
                spec: spec.clone(),
                over: None,
            }),
            EventKind::SpecRevised { spec, .. } => Some(Self {
                spec: spec.clone(),
                over: None,
            }),
            EventKind::GoalRead(read) => Some(Self {
                spec: read.spec.clone(),
                over: Some(read.over.clone()),
            }),
            EventKind::Created { .. }
            | EventKind::Completed { .. }
            | EventKind::Cancelled { .. }
            | EventKind::Reopened { .. }
            | EventKind::Tended { .. }
            | EventKind::CostRevised(_)
            | EventKind::EntryRevised(_) => None,
        }
    }

    /// The content of `record`, where there is one, and this value of the spec register again.
    pub(crate) fn again(
        self,
        record: Option<&Authored>,
        todo: &TodoId,
        at: Datetime,
        actor: &str,
        note: &str,
    ) -> Result<Vec<TodoEvent>, Refusal> {
        let Self { spec, over } = self;
        let bad = |e: prodrome_data::literal::ProdromeError| Refusal::bad_request(e.to_string());
        match (record, over) {
            (Some(record), None) => Ok(vec![respecified(record, spec, at, actor, note)?]),
            (None, None) => Ok(vec![
                mk_spec_revised(todo.as_str(), at, actor, spec, note).map_err(bad)?,
            ]),
            (record, Some(over)) => {
                let content = record
                    .map(|record| respecified(record, fpl::mk_absent(), at, actor, note))
                    .transpose()?;
                let read = mk_goal_read(todo.as_str(), at, actor, spec, over, note).map_err(bad)?;
                Ok(content.into_iter().chain([read]).collect())
            }
        }
    }
}

/// What one todo holds that an act can write and an undo can write again.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Register {
    Content,
    Spec,
    /// What the todo leaves of a goal.
    Cost(TodoId),
    State,
}

impl Register {
    /// The registers `event` writes.
    ///
    /// # Errors
    /// A kind that no later event takes back.
    fn of(event: &TodoEvent) -> Result<Vec<Self>, Refusal> {
        let todo = event.header.todo.as_str();
        match &event.kind {
            EventKind::Created { .. } => Err(created_cannot_be_undone(todo)),
            EventKind::Tended { .. } => Err(tended_cannot_be_undone(todo)),
            EventKind::EntryRevised(_) => Err(entry_cannot_be_undone(todo)),
            EventKind::Completed { .. }
            | EventKind::Cancelled { .. }
            | EventKind::Reopened { .. } => Ok(vec![Self::State]),
            EventKind::SpecRevised { .. } | EventKind::GoalRead(_) => Ok(vec![Self::Spec]),
            EventKind::CostRevised(revised) => Ok(vec![Self::Cost(revised.goal.clone())]),
            EventKind::Authored(record) => Ok(std::iter::once(Self::Content)
                .chain(record.spec().map(|_| Self::Spec))
                .collect()),
        }
    }

    /// Whether `event` writes this register.
    fn written_by(&self, event: &TodoEvent) -> bool {
        Self::of(event).is_ok_and(|written| written.contains(self))
    }
}

type Stream = Vec<(Hash, TodoEvent)>;

/// The last act on a todo: the streams of the todos that it wrote, the undone todo first, and the
/// names of its events.
struct Act {
    streams: Vec<(TodoId, Stream)>,
    names: BTreeSet<Hash>,
    last: Hash,
    note: String,
}

impl Act {
    fn of(nodes: &[Node], todo: &TodoId) -> Option<Self> {
        let own = stream_of(nodes, todo.as_str());
        let (last, event) = own.last()?;
        let (last, note) = (*last, note_of(event));
        let beside: Vec<(&Hash, &TodoEvent)> = nodes
            .iter()
            .filter_map(|node| Some((node.name(), node.event()?)))
            .filter(|(_, other)| {
                other.header.at == event.header.at
                    && other.header.actor == event.header.actor
                    && note_of(other) == note
            })
            .collect();
        let todos = joined(&beside, todo);
        let whole: Vec<&(&Hash, &TodoEvent)> = beside
            .iter()
            .filter(|(_, other)| todos.contains(&other.header.todo))
            .collect();
        let names = if whole.iter().any(|(_, other)| says_a_level(other)) {
            whole.iter().map(|(name, _)| **name).collect()
        } else {
            BTreeSet::from([last])
        };
        let others = whole
            .iter()
            .filter(|(name, _)| names.contains(*name))
            .map(|(_, other)| &other.header.todo)
            .filter(|other| *other != todo)
            .collect::<BTreeSet<_>>();
        let streams = others
            .into_iter()
            .map(|other| (other.clone(), stream_of(nodes, other.as_str())))
            .collect::<Vec<_>>();
        Some(Self {
            streams: std::iter::once((todo.clone(), own))
                .chain(streams)
                .collect(),
            names,
            last,
            note,
        })
    }

    /// The events that give each register of this act its value from before it.
    fn inverse(
        &self,
        at: Datetime,
        actor: &str,
        note: &str,
        untrusted: &Untrusted,
    ) -> Result<Vec<TodoEvent>, Refusal> {
        let mut events = Vec::new();
        for (todo, stream) in &self.streams {
            let mine = |(name, _): &(Hash, TodoEvent)| self.names.contains(name);
            let Some(first) = stream.iter().position(mine) else {
                continue;
            };
            let (before, since) = stream.split_at(first);
            let mut registers = BTreeSet::new();
            for (_, event) in since.iter().filter(|written| mine(written)) {
                registers.extend(Register::of(event)?);
            }
            let later = since
                .iter()
                .filter(|written| !mine(written))
                .any(|(_, event)| registers.iter().any(|one| one.written_by(event)));
            if later {
                return Err(written_since(todo.as_str()));
            }
            events.extend(restored(
                todo, &registers, before, at, actor, note, untrusted,
            )?);
        }
        Ok(events)
    }
}

/// The todos that `events` of one instant join to `todo`: a cost joins its todo and its goal, and a
/// level of a goal joins the goal and the todos that it was read over.
fn joined(events: &[(&Hash, &TodoEvent)], todo: &TodoId) -> BTreeSet<TodoId> {
    let pairs: Vec<(&TodoId, TodoId)> = events
        .iter()
        .flat_map(|(_, event)| {
            let cost = cost_of(event).map(|cost| cost.goal.clone());
            let over = Stated::of(event).and_then(|stated| stated.over);
            let over: Vec<TodoId> = over
                .iter()
                .flat_map(|over| over.left().keys().cloned())
                .collect();
            let todo = &event.header.todo;
            cost.into_iter().chain(over).map(move |other| (todo, other))
        })
        .collect();
    let mut todos = BTreeSet::from([todo.clone()]);
    loop {
        let held = todos.len();
        for (one, other) in &pairs {
            if todos.contains(*one) || todos.contains(other) {
                todos.extend([(*one).clone(), other.clone()]);
            }
        }
        if todos.len() == held {
            return todos;
        }
    }
}

/// What `event` says that its todo leaves of a goal.
fn cost_of(event: &TodoEvent) -> Option<&CostRevised> {
    match &event.kind {
        EventKind::CostRevised(revised) => Some(revised),
        EventKind::Created { .. }
        | EventKind::Authored(_)
        | EventKind::Completed { .. }
        | EventKind::Cancelled { .. }
        | EventKind::Reopened { .. }
        | EventKind::Tended { .. }
        | EventKind::SpecRevised { .. }
        | EventKind::GoalRead(_)
        | EventKind::EntryRevised(_) => None,
    }
}

/// Whether `event` is a part of a level that two todos say together.
fn says_a_level(event: &TodoEvent) -> bool {
    cost_of(event).is_some() || Stated::of(event).is_some_and(|stated| stated.over.is_some())
}

/// The events that give `registers` of `todo` the values they have in `before`.
fn restored(
    todo: &TodoId,
    registers: &BTreeSet<Register>,
    before: &[(Hash, TodoEvent)],
    at: Datetime,
    actor: &str,
    note: &str,
    untrusted: &Untrusted,
) -> Result<Vec<TodoEvent>, Refusal> {
    let id = todo.as_str();
    let record = registers
        .contains(&Register::Content)
        .then(|| authored_before(before).ok_or_else(|| nothing_to_undo(id)))
        .transpose()?;
    let mut events = match (registers.contains(&Register::Spec), &record) {
        (true, record) => stated_before(before, untrusted)
            .ok_or_else(|| first_number_cannot_be_undone(id))?
            .again(record.as_ref(), todo, at, actor, note)?,
        (false, Some(record)) => vec![respecified(record, fpl::mk_absent(), at, actor, note)?],
        (false, None) => Vec::new(),
    };
    for register in registers {
        let event = match register {
            Register::Content | Register::Spec => continue,
            Register::Cost(goal) => {
                let left = left_before(before, goal, untrusted);
                mk_cost_revised(id, at, actor, goal.clone(), left, note)
            }
            Register::State => match state_before(before) {
                State::Open => mk_reopened(id, at, actor, note),
                State::Completed => mk_completed(id, at, actor, note),
                State::Cancelled => mk_cancelled(id, at, actor, note),
            },
        };
        events.push(event.map_err(|e| Refusal::bad_request(e.to_string()))?);
    }
    Ok(events)
}

enum State {
    Open,
    Completed,
    Cancelled,
}

/// The state that `before` ends in: open where no event of it says another.
fn state_before(before: &[(Hash, TodoEvent)]) -> State {
    before
        .iter()
        .rev()
        .find_map(|(_, event)| match &event.kind {
            EventKind::Completed { .. } => Some(State::Completed),
            EventKind::Cancelled { .. } => Some(State::Cancelled),
            EventKind::Reopened { .. } => Some(State::Open),
            EventKind::Created { .. }
            | EventKind::Authored(_)
            | EventKind::Tended { .. }
            | EventKind::SpecRevised { .. }
            | EventKind::CostRevised(_)
            | EventKind::GoalRead(_)
            | EventKind::EntryRevised(_) => None,
        })
        .unwrap_or(State::Open)
}

/// What the todo of `before` left of `goal`: all of it where no write that binds says less.
fn left_before(before: &[(Hash, TodoEvent)], goal: &TodoId, untrusted: &Untrusted) -> Left {
    before
        .iter()
        .rev()
        .filter(|(name, event)| Policy::standing(untrusted, name, event).binds())
        .find_map(|(_, event)| cost_of(event).filter(|cost| cost.goal == *goal))
        .map(|cost| cost.left)
        .unwrap_or(Left::ALL)
}

/// The spec register at the end of `before`. A record's spec counts from any actor, as the register
/// reads it, and a revision only where the policy says it binds.
fn stated_before(before: &[(Hash, TodoEvent)], untrusted: &Untrusted) -> Option<Stated> {
    before.iter().rev().find_map(|(name, event)| {
        let binds = matches!(event.kind, EventKind::Authored(_))
            || Policy::standing(untrusted, name, event).binds();
        Stated::of(event).filter(|_| binds)
    })
}

fn authored_before(before: &[(Hash, TodoEvent)]) -> Option<Authored> {
    before
        .iter()
        .rev()
        .find_map(|(_, event)| authored_of(event))
}

/// The inverse of the last act on `todo`, the undone todo's events first.
///
/// The act is read off every event the chain holds, and not at an instant. `untrusted` says which
/// earlier write binds.
///
/// # Errors
/// There is nothing to invert, the act is one that no event takes back, or a part of it was written
/// again since.
pub fn undo(
    sides: &Sides,
    todo: &str,
    at: Datetime,
    actor: &str,
    untrusted: &Untrusted,
) -> Result<Vec<TodoEvent>, Refusal> {
    let act = last_act(sides, todo)?.ok_or_else(|| nothing_to_undo(todo))?;
    if act.note == STORE_MOVED {
        return Err(Refusal::conflict(format!(
            "the last write of {} moved the store to a new form, which is no act to undo",
            shown(todo)
        )));
    }
    let note = Reversal::Undo { of: act.last }.note();
    act.inverse(at, actor, &note, untrusted)
}

/// The undone act, again: the last act on `todo` is an undo, and this is its inverse.
///
/// # Errors
/// The last act is no undo, or a part of it was written again since.
pub fn redo(
    sides: &Sides,
    todo: &str,
    at: Datetime,
    actor: &str,
    untrusted: &Untrusted,
) -> Result<Vec<TodoEvent>, Refusal> {
    let act = last_act(sides, todo)?.ok_or_else(|| not_an_undo(todo))?;
    match Reversal::of_note(&act.note) {
        Some(Reversal::Undo { .. }) => {
            let note = Reversal::Redo { of: act.last }.note();
            act.inverse(at, actor, &note, untrusted)
        }
        Some(Reversal::Redo { .. }) | None => Err(not_an_undo(todo)),
    }
}

fn last_act(sides: &Sides, todo: &str) -> Result<Option<Act>, Refusal> {
    let todo = TodoId::new(todo).map_err(|e| Refusal::bad_request(e.to_string()))?;
    Ok(Act::of(&sides.0, &todo))
}

fn nothing_to_undo(todo: &str) -> Refusal {
    Refusal::conflict(format!(
        "nothing to undo for {} — its stream carries no event to invert",
        shown(todo)
    ))
}

/// A later write of a register that the act wrote: an undo would take that write back unseen.
fn written_since(todo: &str) -> Refusal {
    Refusal::conflict(format!(
        "{} was changed after this act, and an undo would take that change back too: say the \
         level or the state you want instead",
        shown(todo)
    ))
}

/// `Created` cannot be undone: the id would dangle with no record at all.
fn created_cannot_be_undone(todo: &str) -> Refusal {
    Refusal::conflict(format!(
        "Created cannot be undone: undoing {}'s Created would leave the id \
         dangling with no record — cancel it instead if it should not stand",
        shown(todo)
    ))
}

/// A todo's first priority cannot be undone: a record with none leaves the priority in force.
fn first_number_cannot_be_undone(todo: &str) -> Refusal {
    Refusal::conflict(format!(
        "the first priority of {} cannot be undone: set another one instead",
        shown(todo)
    ))
}

/// A revision of an entry cannot be undone: the entry before it is no event to restore, and the
/// way back is a revision with the old words, or a retirement.
fn entry_cannot_be_undone(todo: &str) -> Refusal {
    Refusal::conflict(format!(
        "EntryRevised cannot be undone: revise or retire the entry of {} with `todo note` instead",
        shown(todo)
    ))
}

/// `Tended` cannot be undone: the tendings are a grow-only set.
fn tended_cannot_be_undone(todo: &str) -> Refusal {
    Refusal::conflict(format!(
        "Tended cannot be undone: {}'s passes are a grow-only set, and a pass \
         recorded stays recorded",
        shown(todo)
    ))
}

fn not_an_undo(todo: &str) -> Refusal {
    Refusal::conflict(format!(
        "the last act on {} is not an undo — there is nothing to redo",
        shown(todo)
    ))
}
