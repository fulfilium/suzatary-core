//! The writes that say what a todo does for its goals: a link, a deadline, a new level and a cancel.
//!
//! [`prodrome_reading::work`] makes the events, and this module carries the acts of the app to it:
//! each act says levels, and no writer of the app builds a cost of its own.

use std::collections::BTreeMap;

use prodrome_data::event::TodoId;
use prodrome_data::instant::{FplError, Instant, instant_of};
use prodrome_data::level::Level;
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::{self, Stores};
use prodrome_reading::course::{self, Course, courses};
use prodrome_reading::groups::{Moved, Plan, located};
use prodrome_reading::view::Read;
use prodrome_reading::work::{self, Hand, Link, Refused};
use prodrome_term::fpl::mk_flat;
use prodrome_term::term::Term;
use prodrome_todo::event::{Left, mk_cost_revised, mk_spec_revised};
use prodrome_todo::group::Group;
use suzatary_base::capability::Datetime;
use suzatary_base::refusal::{Refusal, shown};
use suzatary_base::zone::Moment;
use suzatary_record::moves::{Due, MoveEdit, Moving, moves_of, text};
use suzatary_record::record::{Entry, EventKind, Sides, TodoEvent, authored_of};
use suzatary_record::todo::Patch;
use suzatary_signatures::believed;

use crate::authoring::{already_deferred, respecified};
use crate::members::Parent;
use crate::undo::{STORE_MOVED, Stated};
use crate::view::note_of;

pub use prodrome_reading::work::Cancel;

/// How long before its deadline a todo starts to fall, where nobody said another time. It is the
/// time of `prodrome todo price`.
const LEAD_DAYS: i64 = 3;

/// One act of several parts, where each part is made over the store that the parts before it leave.
struct Desk<'a> {
    sides: Sides,
    written: Vec<TodoEvent>,
    at: Datetime,
    actor: &'a str,
    untrusted: &'a Untrusted,
    note: String,
}

impl<'a> Desk<'a> {
    fn over(
        sides: &Sides,
        at: Datetime,
        actor: &'a str,
        untrusted: &'a Untrusted,
        note: String,
    ) -> Self {
        Self {
            sides: sides.clone(),
            written: Vec::new(),
            at,
            actor,
            untrusted,
            note,
        }
    }

    fn read(&self) -> Result<Read<TodoEvent>, Refusal> {
        prodrome_reading::view::read_with(
            &self.sides.0,
            &self.sides.1,
            self.at,
            self.untrusted,
            &Stores::new(),
        )
        .map_err(|e| Refusal::internal(e.to_string()))
    }

    /// Writes the events that `part` makes for `todo`.
    fn act(
        &mut self,
        todo: &TodoId,
        part: impl FnOnce(&Read<TodoEvent>, Hand<'_>) -> Result<Vec<TodoEvent>, Refused>,
    ) -> Result<(), Refusal> {
        let read = self.read()?;
        let (store, _) = located(entry_of(&read.entries, todo).map_err(said)?);
        let hand = Hand {
            store: &store,
            at: self.at,
            actor: self.actor,
            note: &self.note,
        };
        for event in part(&read, hand).map_err(said)? {
            self.sides = believed::written(&self.sides, &event)
                .map_err(|e| Refusal::bad_request(e.to_string()))?;
            self.written.push(event);
        }
        Ok(())
    }
}

fn entry_of<'e>(rows: &'e [Entry], todo: &TodoId) -> Result<&'e Entry, Refused> {
    rows.iter()
        .find(|entry| entry.key == *todo)
        .ok_or_else(|| Refused::NoSuchTodo(todo.clone()))
}

/// A refusal of the library as the app says it: its own sentence, and "no such todo" as a 404.
fn said(refused: Refused) -> Refusal {
    match refused {
        Refused::NoSuchTodo(todo) => Refusal::no_todo(todo.as_str()),
        refused @ (Refused::Parts(_)
        | Refused::Itself(_)
        | Refused::NotOpen(_)
        | Refused::NoDeadline(_)
        | Refused::Passed(_)
        | Refused::Rhythm(_)
        | Refused::NoLevel(_)
        | Refused::NowAbove { .. }
        | Refused::MissedAbove { .. }
        | Refused::Low { .. }
        | Refused::LowestNow { .. }
        | Refused::LowestRhythm { .. }
        | Refused::LowestMissed { .. }
        | Refused::Moves(_)
        | Refused::Held(_)
        | Refused::Called(_)
        | Refused::Store(_)
        | Refused::Fpl(_)) => Refusal::bad_request(refused.to_string()),
    }
}

/// The events of `event`, a write of a record or of a spec, over the store of `sides`.
///
/// A new level of a goal is the level a person reads, so it says how much no open todo explains. A
/// new deadline keeps the levels of the goals that the todo holds down. Where the store holds no
/// work beside the spec, this is `event` alone.
///
/// # Errors
/// What [`Refused`] says of a new spec.
pub fn stated(
    sides: &Sides,
    event: TodoEvent,
    untrusted: &Untrusted,
) -> Result<Vec<TodoEvent>, Refusal> {
    let Some(Stated { spec, over: None }) = Stated::of(&event) else {
        return Ok(vec![event]);
    };
    let todo = event.header.todo.clone();
    let (at, actor, note) = (
        event.header.at,
        event.header.actor.as_str(),
        note_of(&event),
    );
    let mut desk = Desk::over(sides, at, actor, untrusted, note.clone());
    let read = desk.read()?;
    let Ok(entry) = entry_of(&read.entries, &todo) else {
        return Ok(vec![event]);
    };
    if Parent::of(&spec).own().and_then(already_deferred).is_some() {
        deferrable(&read, entry)?;
    }
    desk.act(&todo, |read, hand| {
        work::revise(&read.entries, &read.set, hand, &todo, spec.clone())
    })?;
    let plain = mk_spec_revised(todo.as_str(), at, actor, spec, &note)
        .map_err(|e| Refusal::bad_request(e.to_string()))?;
    if desk.written == [plain] {
        return Ok(vec![event]);
    }
    let Some(record) = authored_of(&event) else {
        return Ok(desk.written);
    };
    // The record holds the new spec, so that the act is undone as one.
    let (own, rest): (Vec<_>, Vec<_>) = desk.written.into_iter().partition(|written| {
        written.header.todo == todo && matches!(written.kind, EventKind::SpecRevised { .. })
    });
    let spec = own
        .iter()
        .rev()
        .find_map(Stated::of)
        .map_or_else(fpl::mk_absent, |stated| stated.spec);
    let record = respecified(&record, spec, at, actor, &note)?;
    Ok(std::iter::once(record).chain(rest).collect())
}

/// Refuses to put off a todo whose goals read it by a deadline or by a repeat: a deferral is no
/// course, so it would take that away unseen.
fn deferrable(read: &Read<TodoEvent>, entry: &Entry) -> Result<(), Refusal> {
    let name = shown(entry.key.as_str());
    let holds = !moves_of(entry).is_empty();
    for course in courses(entry, &read.set) {
        match course {
            Course::Due(_) => {
                return Err(Refusal::conflict(format!(
                    "{name} has a deadline, and putting it off would take the deadline away: \
                     move the deadline instead"
                )));
            }
            Course::Recurs { .. } if holds => {
                return Err(Refusal::conflict(format!(
                    "{name} repeats and holds a goal down, and putting it off would take the \
                     repeat away: mark it done once instead"
                )));
            }
            Course::Recurs { .. } => {}
        }
    }
    Ok(())
}

/// The events of `first`, and then of `next` over the store that `first` leaves: a new member and
/// the group that takes it in.
///
/// # Errors
/// What [`stated`] refuses, and a `first` that the store does not take.
pub fn stated_after(
    sides: &Sides,
    first: TodoEvent,
    next: TodoEvent,
    untrusted: &Untrusted,
) -> Result<Vec<TodoEvent>, Refusal> {
    let grown =
        believed::written(sides, &first).map_err(|e| Refusal::bad_request(e.to_string()))?;
    let mut events = vec![first];
    events.extend(stated(&grown, next, untrusted)?);
    Ok(events)
}

/// The events that close `todo` without its work done. `how` says what becomes of each goal that it
/// holds down: [`Cancel::NoFault`] takes the hold away, and with [`Cancel::Nobody`] the goal keeps
/// its level.
///
/// # Errors
/// A todo that is not in the store.
pub fn cancel(
    sides: &Sides,
    todo: &str,
    how: Cancel,
    at: Datetime,
    actor: &str,
    untrusted: &Untrusted,
    note: &str,
) -> Result<Vec<TodoEvent>, Refusal> {
    let todo = id(todo)?;
    let mut desk = Desk::over(sides, at, actor, untrusted, note.to_owned());
    desk.act(&todo, |read, hand| {
        work::cancel(&read.entries, hand, &todo, how)
    })?;
    Ok(desk.written)
}

/// The events of the edit `moving`.
///
/// # Errors
/// What [`moved`] refuses, and an edit that changes nothing.
pub fn revise_moves(
    sides: &Sides,
    moving: &Moving,
    now: Moment,
    actor: &str,
    untrusted: &Untrusted,
) -> Result<Vec<TodoEvent>, Refusal> {
    let events = moved(sides, moving, now, actor, untrusted)?;
    if events.is_empty() {
        return Err(Refusal::bad_request(
            "these moves change nothing in this store",
        ));
    }
    Ok(events)
}

/// The events of the edit `moving`: its deadline first, then each goal that it sets, then each goal
/// that it drops. None where every level and every deadline reads as it did.
///
/// # Errors
/// What [`Refused`] says of a link or of a deadline, a goal that is set twice or both set and
/// dropped, and a dropped goal that the todo does not hold down.
pub fn moved(
    sides: &Sides,
    moving: &Moving,
    now: Moment,
    actor: &str,
    untrusted: &Untrusted,
) -> Result<Vec<TodoEvent>, Refusal> {
    let todo = id(&moving.todo)?;
    let (links, leaving) = split(&moving.edits)?;
    let mut desk = Desk::over(sides, now.at, actor, untrusted, moves_note(moving));
    let before = desk.read()?;
    let entry = entry_of(&before.entries, &todo).map_err(said)?;
    if !entry.is_open() {
        return Err(said(Refused::NotOpen(todo)));
    }
    let held = moves_of(entry);
    if let Some(goal) = leaving.iter().find(|goal| !held.contains(goal)) {
        return Err(Refusal::bad_request(format!(
            "the todo does not help {}, so there is nothing to take off",
            shown(goal.as_str())
        )));
    }
    let at = instant_of(now.at);
    if let Patch::Set(due) = moving.due {
        desk.act(&todo, |read, hand| dated(read, hand, &todo, due, now))?;
    }
    for link in &links {
        desk.act(&todo, |read, hand| {
            work::link(&read.entries, &read.set, hand, &todo, link)
        })?;
    }
    stands(&desk.read()?, &todo, &links, at)?;
    for goal in leaving {
        desk.act(&todo, |read, hand| dropped(read, hand, &todo, goal))?;
    }
    let after = desk.read()?;
    if said_of(&before, &todo, at)? == said_of(&after, &todo, at)? {
        return Ok(Vec::new());
    }
    Ok(desk.written)
}

/// How far the level of a missed deadline may read from the one said: half of a whole percent.
const SAID: f64 = 0.005;

/// Refuses levels of a missed deadline that cannot all be: a todo has one deadline, so a later link
/// can move what an earlier one said.
fn stands(
    read: &Read<TodoEvent>,
    todo: &TodoId,
    links: &[&Link],
    at: Instant,
) -> Result<(), Refusal> {
    let reads = levels(read, entry_of(&read.entries, todo).map_err(said)?, at)
        .map_err(|e| said(Refused::Fpl(e)))?;
    for link in links {
        let (Some(asked), Some(reads)) = (
            link.missed.map(Level::get),
            reads.get(&link.goal).and_then(|moved| moved.missed),
        ) else {
            continue;
        };
        if (reads - asked).abs() > SAID + f64::EPSILON {
            let goal = shown(link.goal.as_str());
            return Err(Refusal::bad_request(format!(
                "one deadline serves every goal of {}, so with the other levels as you say them \
                 {goal} would stand at {:.0}% once it has passed, and not at {:.0}%; say {:.0}% \
                 for {goal}, or change the others",
                shown(todo.as_str()),
                100.0 * reads,
                100.0 * asked,
                100.0 * reads,
            )));
        }
    }
    Ok(())
}

/// The goals that `edits` set and the goals that they drop.
fn split(edits: &[MoveEdit]) -> Result<(Vec<&Link>, Vec<&TodoId>), Refusal> {
    let mut links: BTreeMap<&TodoId, &Link> = BTreeMap::new();
    let mut leaving = Vec::new();
    for edit in edits {
        match edit {
            MoveEdit::Set(link) => {
                if links.insert(&link.goal, link).is_some() {
                    return Err(Refusal::bad_request(format!(
                        "{} is set twice, so state its level once",
                        shown(link.goal.as_str())
                    )));
                }
            }
            MoveEdit::Drop(goal) => leaving.push(goal),
        }
    }
    if let Some(goal) = leaving.iter().find(|goal| links.contains_key(*goal)) {
        return Err(Refusal::bad_request(format!(
            "{} is both set and dropped",
            shown(goal.as_str())
        )));
    }
    Ok((links.into_values().collect(), leaving))
}

/// The events that give `todo` the deadline `due`, or take its deadline away. What is felt of the
/// todo now is what it was, and a day takes the place of a repeat.
fn dated(
    read: &Read<TodoEvent>,
    hand: Hand<'_>,
    todo: &TodoId,
    due: Due,
    now: Moment,
) -> Result<Vec<TodoEvent>, Refused> {
    let entry = entry_of(&read.entries, todo)?;
    let in_parts = Parent::of(entry.spec()).has_members();
    let standing = courses(entry, &read.set)
        .into_iter()
        .find_map(|course| match course {
            Course::Due(due) => Some(due),
            Course::Recurs { .. } => None,
        });
    let at = instant_of(now.at);
    let felt = Plan::read_unpriced(&read.entries, at, &read.set)
        .map_err(Refused::Fpl)?
        .level(&located(entry))
        .unwrap_or(1.0);
    let spec: Term = match (due, standing) {
        (Due::Never, None) => return Ok(Vec::new()),
        (Due::Never | Due::Day(_), _) if in_parts => return Err(Refused::Parts(todo.clone())),
        (Due::Never, Some(_)) => mk_flat(felt).map_err(Refused::Fpl)?,
        (Due::Day(day), standing) => {
            let end = now.zone.end(day);
            if end <= at {
                return Err(Refused::Passed(todo.clone()));
            }
            let lead = standing.map_or_else(|| chrono::Duration::days(LEAD_DAYS), |due| due.lead);
            let due = course::Due {
                felt: None,
                last: 0.0,
                end,
                lead,
            };
            due.spec(felt, at).map_err(Refused::Fpl)?
        }
    };
    work::revise(&read.entries, &read.set, hand, todo, spec)
}

/// The events after which `todo` no longer holds `goal` down. An open goal keeps the level it has
/// now, and no todo explains the part that this one did. A goal with a function that moves with time
/// has no level to keep, so it reads its own function.
fn dropped(
    read: &Read<TodoEvent>,
    hand: Hand<'_>,
    todo: &TodoId,
    goal: &TodoId,
) -> Result<Vec<TodoEvent>, Refused> {
    let entry = entry_of(&read.entries, todo)?;
    let level = levels(read, entry, instant_of(hand.at))
        .map_err(Refused::Fpl)?
        .get(goal)
        .and_then(|moved| moved.now)
        .and_then(|now| Level::new(now).ok());
    let free = || {
        mk_cost_revised(
            todo.as_str(),
            hand.at,
            hand.actor,
            goal.clone(),
            Left::ALL,
            hand.note,
        )
        .map(|event| vec![event])
        .map_err(Refused::Store)
    };
    let Some(level) = level else {
        return free();
    };
    let link = Link {
        goal: goal.clone(),
        now: None,
        done: Some(level),
        missed: None,
    };
    match work::link(&read.entries, &read.set, hand, todo, &link) {
        Err(Refused::Moves(_)) => free(),
        events => events,
    }
}

fn levels(
    read: &Read<TodoEvent>,
    todo: &Entry,
    at: Instant,
) -> Result<BTreeMap<TodoId, Moved>, FplError> {
    Ok(Plan::moved_with(&read.entries, [todo], at, &read.set)?
        .remove(&located(todo))
        .unwrap_or_default())
}

/// A level as two readings of it are compared: to a part in a billion, since a cost is a quotient
/// of two levels and rounds.
fn rounded(level: f64) -> String {
    format!("{level:.9}")
}

type Levels = [Option<String>; 3];

/// Everything that a page says of a todo and its goals.
#[derive(PartialEq)]
struct Shown {
    goals: BTreeMap<TodoId, Levels>,
    courses: Vec<Course>,
    own: Option<String>,
}

/// What a page says of `todo` at `at`.
fn said_of(read: &Read<TodoEvent>, todo: &TodoId, at: Instant) -> Result<Shown, Refusal> {
    let entry = entry_of(&read.entries, todo).map_err(said)?;
    let goals = levels(read, entry, at)
        .map_err(|e| said(Refused::Fpl(e)))?
        .into_iter()
        .map(|(goal, moved)| {
            let all = [moved.now, moved.done, moved.missed].map(|level| level.map(rounded));
            (goal, all)
        })
        .collect();
    Ok(Shown {
        goals,
        courses: courses(entry, &read.set),
        own: entry.value().ok().flatten().map(rounded),
    })
}

/// The events that give `todo` the level `percent`, where that level is its own to say. A todo
/// with a deadline keeps it, and falls from `percent`.
///
/// # Errors
/// A todo that is not on the chain, a group, a todo that holds a goal down, a deadline that has
/// passed, and a conflict of two deadlines.
pub fn revise_percent(
    sides: &Sides,
    todo: &str,
    percent: Level,
    why: &str,
    now: Moment,
    actor: &str,
    untrusted: &Untrusted,
) -> Result<Vec<TodoEvent>, Refusal> {
    let todo = id(todo)?;
    let read = Desk::over(sides, now.at, actor, untrusted, String::new()).read()?;
    let entry = entry_of(&read.entries, &todo).map_err(said)?;
    let name = shown(todo.as_str());
    let goals = moves_of(entry);
    if let Some(goal) = goals.first() {
        return Err(Refusal::conflict(format!(
            "{name} moves {}, so its own percent would change nothing: state the level of the goal \
             once {name} is done, as in --moves +{goal}=0.7",
            goals
                .iter()
                .map(TodoId::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    if Group::of_term(entry.spec()).is_some() {
        return Err(Refusal::conflict(format!(
            "{name} is a group, which reads its members and has no percent of its own"
        )));
    }
    let dues: Vec<course::Due> = courses(entry, &read.set)
        .into_iter()
        .filter_map(|course| match course {
            Course::Due(due) => Some(due),
            Course::Recurs { .. } => None,
        })
        .collect();
    let own = match dues[..] {
        [] => mk_flat(percent.get()),
        [due] => due.spec(percent.get(), instant_of(now.at)),
        [_, _, ..] => {
            return Err(Refusal::conflict(format!(
                "{name} has two deadlines in conflict: state one first, with --due"
            )));
        }
    }
    .map_err(|e| Refusal::bad_request(e.to_string()))?;
    let event = mk_spec_revised(todo.as_str(), now.at, actor, own, why)
        .map_err(|e| Refusal::bad_request(e.to_string()))?;
    stated(sides, event, untrusted)
}

/// Whether `event` writes what explains a goal and no new judgement of its level: a link and a
/// deadline write such an event on each goal, and so does the move of a store.
#[must_use]
pub fn bookkeeping(event: &TodoEvent) -> bool {
    let note = note_of(event);
    if note == STORE_MOVED {
        return true;
    }
    matches!(event.kind, EventKind::GoalRead(_))
        && edits_noted(&note).is_some_and(|edits| {
            !edits.iter().any(|edit| match edit {
                MoveEdit::Set(link) => link.goal == event.header.todo && link.now.is_some(),
                MoveEdit::Drop(_) => false,
            })
        })
}

/// The edits that [`moves_note`] printed in `note`, and `None` for any other note.
fn edits_noted(note: &str) -> Option<Vec<MoveEdit>> {
    let said = note.strip_prefix("moves ")?;
    let said = said.split_once(": ").map_or(said, |(said, _)| said);
    let mut words = said.split_whitespace();
    let mut edits = Vec::new();
    while let Some(word) = words.next() {
        if word == "due" {
            text::due(words.next()?).ok()?;
        } else {
            edits.push(text::move_edit(word).ok()?);
        }
    }
    Some(edits)
}

/// The note of a write of moves: what it set and dropped, and why.
fn moves_note(moving: &Moving) -> String {
    let said = moving
        .edits
        .iter()
        .map(ToString::to_string)
        .chain(match &moving.due {
            Patch::Keep => None,
            Patch::Set(due) => Some(format!("due {due}")),
        })
        .collect::<Vec<_>>()
        .join(" ");
    match moving.why.as_str() {
        "" => format!("moves {said}"),
        why => format!("moves {said}: {why}"),
    }
}

fn id(todo: &str) -> Result<TodoId, Refusal> {
    TodoId::new(todo).map_err(|e| Refusal::bad_request(e.to_string()))
}
