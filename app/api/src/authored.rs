//! A todo written from the fields a person typed, spelled by the one function a tab's worker and
//! the box's tests both run. Nothing here appends; the caller seals what it spelled.

use prodrome_data::event::TodoId;
use prodrome_data::event::canonical;
use prodrome_data::policy::Untrusted;
use prodrome_reading::work::Link;
use prodrome_todo::event::mk_completed;
use prodrome_todo::group::{Edge, Referent};
use suzatary_base::capability::{Datetime, Typeset};
use suzatary_base::refusal::{Refusal, shown};
use suzatary_base::zone::{Moment, Zone};
use suzatary_inbox::situations;
use suzatary_record::level::Level;
use suzatary_record::moves::{Due, MoveEdit, Moving};
use suzatary_record::record::{Sides, TodoEvent, authored_of};
use suzatary_record::todo::{Cycle, Patch, Price, TodoPatch};
use suzatary_signatures::believed::{self, Believed};
use suzatary_todo::authoring;
use suzatary_todo::held::Held;
use suzatary_todo::members;
use suzatary_todo::waits::Waits;
use suzatary_todo::work::{self, Cancel};

use crate::routes::todo_id;
use crate::wire::{
    Attachment, Edited, Gives, Grouped, Levelled, NewTodo, Spelled, Timing, UpdateTodo,
};

/// What a write is judged against besides the chain's own events.
#[derive(Clone, Copy)]
pub struct Writing<'a> {
    pub chain: &'a str,
    pub untrusted: &'a Untrusted,
    pub zone: Zone,
}

/// A write's events: the todo's own and those sealed after it.
#[derive(Debug, Clone)]
pub struct Written {
    pub todo: String,
    pub event: TodoEvent,
    /// The events sealed after it, in order: a subtodo's parent revision.
    pub follows: Vec<TodoEvent>,
}

impl Written {
    /// The write of `events`, which one act on `todo` made.
    ///
    /// # Errors
    /// There is no event: the act changes nothing.
    pub fn of(todo: &str, events: Vec<TodoEvent>) -> Result<Self, Refusal> {
        let mut events = events.into_iter();
        Ok(Self {
            todo: todo.to_owned(),
            event: events
                .next()
                .ok_or_else(|| Refusal::bad_request("Nothing is changed yet."))?,
            follows: events.collect(),
        })
    }

    /// The events in the order they are sealed: the todo's own, then those that follow.
    #[must_use]
    pub fn into_events(self) -> Vec<TodoEvent> {
        std::iter::once(self.event).chain(self.follows).collect()
    }

    /// The events as they print.
    #[must_use]
    pub fn spelled(&self) -> Spelled {
        Spelled {
            todo: self.todo.clone(),
            event: canonical(&self.event),
            follows: self.follows.iter().map(canonical).collect(),
        }
    }
}

/// Why this priority when the optional line is blank: where the number came from.
pub(crate) const APP_RATIONALE: &str = "Set by hand in the app.";
/// An action line, not a document.
pub(crate) const MAX_BODY_CHARS: usize = 2000;
/// A sentence.
pub(crate) const MAX_RATIONALE_CHARS: usize = 500;
/// A screen and a half, generously.
pub(crate) const MAX_DETAIL_CHARS: usize = 8000;
/// A sentence.
pub(crate) const MAX_WAITING_ON_CHARS: usize = 500;
/// A checklist that long is a mistake, not a todo.
pub(crate) const MAX_SUBTODOS: usize = 200;

/// A new todo through the one authoring path, under an id no event has mentioned.
///
/// # Errors
/// The fields or the parent are refused, in the words a person reads.
pub fn add(
    sides: &Sides,
    new: &NewTodo,
    at: Datetime,
    actor: &str,
    writing: Writing<'_>,
    typeset: &dyn Typeset,
) -> Result<Written, Refusal> {
    let mut fields = new.fields.clone();
    capped("body", &fields.body, MAX_BODY_CHARS)?;
    capped("rationale", &fields.rationale, MAX_RATIONALE_CHARS)?;
    capped("detail", &fields.detail, MAX_DETAIL_CHARS)?;
    capped("waiting_on", &fields.waiting_on, MAX_WAITING_ON_CHARS)?;
    if fields.rationale.trim().is_empty() {
        APP_RATIONALE.clone_into(&mut fields.rationale);
    }
    let taken: std::collections::BTreeSet<String> = sides
        .0
        .iter()
        .filter_map(|node| node.event())
        .map(|e| e.header.todo.as_str().to_owned())
        .collect();
    let todo = match &new.id {
        None => authoring::fresh_id(&authoring::slug(&fields.body), &taken),
        Some(named) => {
            let named = todo_id(named)?.to_owned();
            if taken.contains(&named) {
                return Err(Refusal::conflict(format!(
                    "todo {} already exists — the chain has mentioned it before",
                    shown(&named)
                )));
            }
            named
        }
    };
    let waits = &Waits::of(writing.chain, sides, at, writing.untrusted)?;
    let now = Moment {
        at,
        zone: writing.zone,
    };
    let new_todo = authoring::NewTodo {
        todo: todo.clone(),
        fields,
        source: None,
        subtodos: Vec::new(),
    };
    let Some(parent) = &new.parent else {
        let event = authoring::build_todo(&new_todo, now, actor, waits, typeset)?;
        return Ok(Written {
            todo,
            event,
            follows: Vec::new(),
        });
    };
    let believed =
        Believed::of(sides, at, writing.untrusted).map_err(|e| Refusal::internal(e.to_string()))?;
    let held = Held::of(&believed, todo_id(parent)?)?;
    let (child, revision) = authoring::build_subtodo(
        &new_todo,
        &held,
        &believed.stores(),
        now,
        actor,
        waits,
        typeset,
    )?;
    Written::of(
        &todo,
        work::stated_after(sides, child, revision, writing.untrusted)?,
    )
}

/// A new situation, and where it stands.
#[derive(Debug, Clone)]
pub struct Situating {
    /// The id; made from the title when absent.
    pub id: Option<String>,
    pub title: String,
    pub level: Level,
    pub why: String,
    /// The component that names it as a member, revised in the same act.
    pub component: Option<String>,
}

/// A new situation: its record, and its component's revision when it names one.
///
/// # Errors
/// The fields or the component are refused, in the words a person reads.
pub fn add_situation(
    sides: &Sides,
    new: &Situating,
    at: Datetime,
    actor: &str,
    writing: Writing<'_>,
    typeset: &dyn Typeset,
) -> Result<Written, Refusal> {
    let carried = NewTodo {
        fields: situations::fields(&new.title, &new.why),
        id: new.id.clone(),
        parent: None,
    };
    let written = add(sides, &carried, at, actor, writing, typeset)?;
    let Some(record) = authored_of(&written.event) else {
        return Err(Refusal::internal("an authored todo is an Authored event"));
    };
    let written = Written {
        event: situations::levelled(&record, &new.level, at, actor)?,
        ..written
    };
    let revision = new
        .component
        .as_deref()
        .map(|component| {
            let member =
                TodoId::new(&written.todo).map_err(|e| Refusal::bad_request(e.to_string()))?;
            recomposed(
                sides,
                todo_id(component)?,
                &[Edge::to(member)],
                &[],
                at,
                actor,
                writing,
            )
        })
        .transpose()?;
    Ok(Written {
        follows: revision.into_iter().flatten().collect(),
        ..written
    })
}

/// A situation's new level, with the reason for it.
#[derive(Debug, Clone)]
pub struct Levelling {
    pub todo: String,
    pub level: Level,
    pub why: String,
}

/// A new level for a situation, with the reason.
///
/// # Errors
/// The todo is not on the chain or is not a situation, or the reason is blank.
pub fn set_level(
    sides: &Sides,
    new: &Levelling,
    at: Datetime,
    actor: &str,
    writing: Writing<'_>,
) -> Result<Written, Refusal> {
    let Levelling { todo, level, why } = new;
    let id = todo_id(todo)?;
    let before = Held::read(sides, id, at, writing.untrusted)?.stretch(at);
    capped("rationale", why, MAX_RATIONALE_CHARS)?;
    let event = situations::set_level(&before, level, why, at, actor)?;
    Written::of(id, work::stated(sides, event, writing.untrusted)?)
}

/// What a todo does for its goals, and its deadline, revised.
///
/// # Errors
/// The todo or a goal is refused, in the words a person reads (`work::revise_moves`).
pub fn revise_moves(
    sides: &Sides,
    new: &Moving,
    at: Datetime,
    actor: &str,
    writing: Writing<'_>,
) -> Result<Written, Refusal> {
    let moment = Moment {
        at,
        zone: writing.zone,
    };
    let events = work::revise_moves(sides, new, moment, actor, writing.untrusted)?;
    Written::of(&new.todo, events)
}

/// A todo's own percent as a person set it, through the function `todo update --percent` runs.
///
/// # Errors
/// The percent is outside 0 to 100, or `work::revise_percent` refuses the todo.
pub fn percent(
    sides: &Sides,
    todo: &str,
    percent: u8,
    why: &str,
    at: Datetime,
    actor: &str,
    writing: Writing<'_>,
) -> Result<Written, Refusal> {
    let moment = Moment {
        at,
        zone: writing.zone,
    };
    let level = prodrome_data::level::Level::new(f64::from(percent) / 100.0)
        .map_err(|e| Refusal::bad_request(e.to_string()))?;
    let events = work::revise_percent(sides, todo, level, why, moment, actor, writing.untrusted)?;
    Written::of(todo, events)
}

/// A situation's level as a person set it, through the function `situation set` runs.
///
/// # Errors
/// The level is outside 0 to 100, or `set_level` refuses the situation.
pub fn level(
    sides: &Sides,
    set: &Levelled,
    at: Datetime,
    actor: &str,
    writing: Writing<'_>,
) -> Result<Written, Refusal> {
    let Levelled {
        situation,
        percent,
        why,
    } = set;
    let new = Levelling {
        todo: situation.clone(),
        level: Level::new(f64::from(*percent) / 100.0)?,
        why: why.clone(),
    };
    set_level(sides, &new, at, actor, writing)
}

/// One Save of the Edit sheet: an event for each part of the todo that changes, then one for each
/// group.
///
/// # Errors
/// A part is refused, in the words a person reads, or nothing changes.
pub fn edit(
    sides: &Sides,
    edited: &Edited,
    at: Datetime,
    actor: &str,
    writing: Writing<'_>,
    typeset: &dyn Typeset,
) -> Result<Written, Refusal> {
    let Edited {
        todo,
        body,
        detail,
        waiting_on,
        timing,
        goals,
        groups,
    } = edited;
    let now = Moment {
        at,
        zone: writing.zone,
    };
    let patch = TodoPatch {
        body: body.clone().into(),
        detail: detail.clone().into(),
        clear_waiting_on: waiting_on.as_deref() == Some(""),
        waiting_on: waiting_on.clone().into(),
        price: match timing {
            Some(Timing::Every { days }) => Patch::Set(Price::Recur(Cycle::every(*days))),
            Some(Timing::Due { .. } | Timing::Never) | None => Patch::Keep,
        },
        rationale: match timing {
            Some(Timing::Every { .. }) => Patch::Set(APP_RATIONALE.to_owned()),
            Some(Timing::Due { .. } | Timing::Never) | None => Patch::Keep,
        },
        ..TodoPatch::default()
    };
    let mut done = Done {
        sides: sides.clone(),
        events: Vec::new(),
    };
    if !patch.is_empty() {
        let update = UpdateTodo {
            todo: todo.clone(),
            patch,
            note: String::new(),
        };
        let updated = self::update(&done.sides, &update, at, actor, writing, typeset)?;
        done.then(updated.into_events())?;
    }
    let due = match timing {
        None => Patch::Keep,
        Some(Timing::Due { day }) => Patch::Set(Due::Day(*day)),
        Some(Timing::Never) => Patch::Set(Due::Never),
        // The repeat is the todo's new function, and it takes the place of a deadline.
        Some(Timing::Every { .. }) => Patch::Keep,
    };
    match timing {
        Some(Timing::Due { .. } | Timing::Never) => {
            let held = Held::read(&done.sides, todo_id(todo)?, at, writing.untrusted)?;
            if let Some(event) = authoring::stop_repeating(&held, now, actor)? {
                let events = work::stated(&done.sides, event, writing.untrusted)?;
                done.then(events)?;
            }
        }
        Some(Timing::Every { .. }) | None => {}
    }
    if due != Patch::Keep || !goals.is_empty() {
        let moving = Moving {
            todo: todo.clone(),
            edits: goals
                .iter()
                .map(move_edit)
                .collect::<Result<_, Refusal>>()?,
            due,
            why: String::new(),
        };
        let events = work::moved(&done.sides, &moving, now, actor, writing.untrusted)?;
        done.then(events)?;
    }
    for Grouped { group, how } in groups {
        let events = regroup(&done.sides, group, todo, *how, at, actor, writing)?;
        done.then(events)?;
    }
    Written::of(todo, done.events)
}

/// The parts of one Save that are made, and the store that they leave for the next part.
struct Done {
    sides: Sides,
    events: Vec<TodoEvent>,
}

impl Done {
    fn then(&mut self, events: Vec<TodoEvent>) -> Result<(), Refusal> {
        for event in events {
            self.sides = believed::written(&self.sides, &event)
                .map_err(|e| Refusal::bad_request(e.to_string()))?;
            self.events.push(event);
        }
        Ok(())
    }
}

fn move_edit(said: &Gives) -> Result<MoveEdit, Refusal> {
    let goal = |text: &str| TodoId::new(text).map_err(|e| Refusal::bad_request(e.to_string()));
    let level = |percent: u8| {
        prodrome_data::level::Level::new(f64::from(percent) / 100.0)
            .map_err(|e| Refusal::bad_request(e.to_string()))
    };
    Ok(match said {
        Gives::Set {
            goal: id,
            now,
            done,
            missed,
        } => MoveEdit::Set(Link {
            goal: goal(id)?,
            now: now.map(level).transpose()?,
            done: done.map(level).transpose()?,
            missed: missed.map(level).transpose()?,
        }),
        Gives::Drop { goal: id } => MoveEdit::Drop(goal(id)?),
    })
}

/// How a todo ends: done, or given up, and then what becomes of the goals it holds down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Completed,
    Cancelled(Cancel),
}

/// What ends a todo, and how.
#[derive(Clone, Copy)]
pub struct Close<'a> {
    pub todo: &'a str,
    pub how: Ending,
    pub note: &'a str,
}

/// A todo ended: its completion or its cancellation. The plan reads what that does for its goals.
///
/// # Errors
/// The todo is not on the chain, or the event is refused, in the words a person reads.
pub fn end(
    sides: &Sides,
    close: &Close<'_>,
    at: Datetime,
    actor: &str,
    writing: Writing<'_>,
) -> Result<Written, Refusal> {
    let Close { todo, how, note } = *close;
    let id = todo_id(todo)?;
    if suzatary_todo::todos::current(&sides.0, at, id).is_none() {
        return Err(Refusal::no_todo(id));
    }
    let events = match how {
        Ending::Completed => vec![
            mk_completed(id, at, actor, note)
                .map_err(|failed| Refusal::bad_request(failed.to_string()))?,
        ],
        Ending::Cancelled(cancel) => {
            work::cancel(sides, id, cancel, at, actor, writing.untrusted, note)?
        }
    };
    Written::of(id, events)
}

/// A change to one todo, from a record it already has.
///
/// # Errors
/// The todo is not on the chain, or the change is refused, in the words a person reads.
pub fn update(
    sides: &Sides,
    request: &UpdateTodo,
    at: Datetime,
    actor: &str,
    writing: Writing<'_>,
    typeset: &dyn Typeset,
) -> Result<Written, Refusal> {
    let UpdateTodo { todo, patch, note } = request;
    let id = todo_id(todo)?.to_owned();
    let before = Held::read(sides, &id, at, writing.untrusted)?;
    capped_patch(patch)?;
    let event = authoring::update_todo(
        &before,
        patch,
        Moment {
            at,
            zone: writing.zone,
        },
        actor,
        &Waits::of(writing.chain, sides, at, writing.untrusted)?,
        note,
        typeset,
    )?;
    Written::of(&id, work::stated(sides, event, writing.untrusted)?)
}

/// `member` attached to `group` or detached from it, as a revision of the group.
fn regroup(
    sides: &Sides,
    group: &str,
    member: &str,
    how: Attachment,
    at: Datetime,
    actor: &str,
    writing: Writing<'_>,
) -> Result<Vec<TodoEvent>, Refusal> {
    let member = TodoId::new(todo_id(member)?).map_err(|e| Refusal::bad_request(e.to_string()))?;
    let (add, remove) = match how {
        Attachment::Attach => (vec![Edge::to(member)], Vec::new()),
        Attachment::Detach => (Vec::new(), vec![Referent::Here(member)]),
    };
    recomposed(sides, todo_id(group)?, &add, &remove, at, actor, writing)
}

/// `group` with `add` attached and `remove` detached, through the function `todo update
/// --members` runs.
fn recomposed(
    sides: &Sides,
    group: &str,
    add: &[Edge],
    remove: &[Referent],
    at: Datetime,
    actor: &str,
    writing: Writing<'_>,
) -> Result<Vec<TodoEvent>, Refusal> {
    let believed =
        Believed::of(sides, at, writing.untrusted).map_err(|e| Refusal::internal(e.to_string()))?;
    let event = members::recompose(
        &Held::of(&believed, group)?,
        add,
        remove,
        &Patch::Keep,
        &believed.stores(),
        at,
        actor,
    )?;
    work::stated(sides, event, writing.untrusted)
}

/// A change's prose within the caps a new todo's has.
fn capped_patch(patch: &suzatary_record::todo::TodoPatch) -> Result<(), Refusal> {
    for (name, text, cap) in [
        ("body", &patch.body, MAX_BODY_CHARS),
        ("detail", &patch.detail, MAX_DETAIL_CHARS),
        ("detail_append", &patch.detail_append, MAX_DETAIL_CHARS),
        ("rationale", &patch.rationale, MAX_RATIONALE_CHARS),
        ("waiting_on", &patch.waiting_on, MAX_WAITING_ON_CHARS),
    ] {
        if let Some(text) = text.set() {
            capped(name, text, cap)?;
        }
    }
    if let Some(subtodos) = patch.subtodos.set() {
        if subtodos.len() > MAX_SUBTODOS {
            return Err(Refusal::bad_request(format!(
                "subtodos is capped at {MAX_SUBTODOS} lines, got {}",
                subtodos.len()
            )));
        }
        for sub in subtodos {
            capped("subtodos[].body", &sub.body, MAX_BODY_CHARS)?;
        }
    }
    Ok(())
}

fn capped(name: &str, text: &str, cap: usize) -> Result<(), Refusal> {
    let count = text.chars().count();
    if count > cap {
        return Err(Refusal::bad_request(format!(
            "{name} is capped at {cap} characters, got {count}"
        )));
    }
    Ok(())
}
