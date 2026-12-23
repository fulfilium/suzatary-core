//! A todo written from the fields a person typed, spelled by the one function a tab's worker and
//! the box's tests both run. Nothing here appends; the caller seals what it spelled.

use prodrome_data::event::TodoId;
use prodrome_data::event::canonical;
use prodrome_data::policy::Untrusted;
use prodrome_reading::work::Link;
use prodrome_todo::event::{mk_cancelled, mk_completed};
use prodrome_todo::group::{Edge, Referent};
use suzatary_base::capability::{Datetime, Typeset};
use suzatary_base::refusal::{Refusal, shown};
use suzatary_base::zone::{Moment, Zone};
use suzatary_inbox::situations::{self, Situation};
use suzatary_record::level::Level;
use suzatary_record::moves::{self, MoveEdit, Moving};
use suzatary_record::record::{Sides, TodoEvent};
use suzatary_record::todo::Patch;
use suzatary_signatures::believed::Believed;
use suzatary_todo::authoring;
use suzatary_todo::members;
use suzatary_todo::waits::Waits;

use crate::routes::todo_id;
use crate::wire::{Attachment, Gives, Levelled, Membership, Moved, NewTodo, Spelled, UpdateTodo};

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
        .map(|e| e.todo().as_str().to_owned())
        .collect();
    let todo = match &new.id {
        None => authoring::fresh_id(&authoring::slug(&fields.body)?, &taken)?,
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
    let Some(record) = suzatary_todo::todos::current(&sides.0, at, todo_id(parent)?) else {
        return Err(Refusal::not_found(format!(
            "no todo with id {} on the chain to be a parent",
            shown(parent)
        )));
    };
    let believed =
        Believed::of(sides, at, writing.untrusted).map_err(|e| Refusal::internal(e.to_string()))?;
    let (event, revision) = authoring::build_subtodo(
        &new_todo,
        &record,
        &believed.stores(),
        now,
        actor,
        waits,
        typeset,
    )?;
    Ok(Written {
        todo,
        event,
        follows: vec![revision],
    })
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
    let TodoEvent::Authored(record) = &written.event else {
        return Err(Refusal::internal("an authored todo is an Authored event"));
    };
    let written = Written {
        event: situations::levelled(record, &new.level, at, actor)?,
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
        follows: revision.into_iter().collect(),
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
    typeset: &dyn Typeset,
) -> Result<Written, Refusal> {
    let Levelling { todo, level, why } = new;
    let id = todo_id(todo)?;
    let key = TodoId::new(id).map_err(|e| Refusal::bad_request(e.to_string()))?;
    let Some(before) = Situation::read(sides, &key, at, writing.untrusted)? else {
        return Err(Refusal::not_found(format!(
            "no todo with id {} on the chain",
            shown(id)
        )));
    };
    capped("rationale", why, MAX_RATIONALE_CHARS)?;
    let event = situations::set_level(
        &before,
        level,
        why,
        Moment {
            at,
            zone: writing.zone,
        },
        actor,
        &Waits::of(writing.chain, sides, at, writing.untrusted)?,
        typeset,
    )?;
    Ok(Written {
        todo: id.to_owned(),
        event,
        follows: Vec::new(),
    })
}

/// A todo's moves revised, in one event that states all its effects.
///
/// # Errors
/// The todo or a situation is refused, in the words a person reads (`authoring::revise_effects`).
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
    let event = authoring::revise_effects(sides, new, moment, actor, writing.untrusted)?;
    Ok(Written {
        todo: new.todo.clone(),
        event,
        follows: Vec::new(),
    })
}

/// A todo's own percent as a person set it, through the function `todo update --percent` runs.
///
/// # Errors
/// The percent is outside 0 to 100, or `authoring::revise_percent` refuses the todo.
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
    let event =
        authoring::revise_percent(sides, todo, level, why, moment, actor, writing.untrusted)?;
    Ok(Written {
        todo: todo.to_owned(),
        event,
        follows: Vec::new(),
    })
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
    typeset: &dyn Typeset,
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
    set_level(sides, &new, at, actor, writing, typeset)
}

/// A todo's moves as a person edited them, through the function `todo update --moves` runs.
///
/// # Errors
/// A situation, a level or the day is refused, or `revise_moves` refuses the moves.
pub fn moves(
    sides: &Sides,
    moved: &Moved,
    at: Datetime,
    actor: &str,
    writing: Writing<'_>,
) -> Result<Written, Refusal> {
    let Moved { todo, edits, due } = moved;
    let edits = edits
        .iter()
        .map(move_edit)
        .collect::<Result<_, Refusal>>()?;
    let due = match due {
        None => Patch::Keep,
        Some(day) => Patch::Set(moves::text::due(day).map_err(Refusal::bad_request)?),
    };
    let moving = Moving {
        todo: todo.clone(),
        edits,
        due,
        why: String::new(),
    };
    revise_moves(sides, &moving, at, actor, writing)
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
            done,
            missed,
        } => MoveEdit::Set(Link {
            goal: goal(id)?,
            done: level(*done)?,
            missed: missed.map(level).transpose()?,
        }),
        Gives::Drop { goal: id } => MoveEdit::Drop(goal(id)?),
    })
}

/// How a todo ends: done, or given up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Completed,
    Cancelled,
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
) -> Result<Written, Refusal> {
    let Close { todo, how, note } = *close;
    let id = todo_id(todo)?;
    if suzatary_todo::todos::current(&sides.0, at, id).is_none() {
        return Err(Refusal::not_found(format!(
            "no todo with id {} on the chain",
            shown(id)
        )));
    }
    let event = match how {
        Ending::Completed => mk_completed(id, at, actor, note),
        Ending::Cancelled => mk_cancelled(id, at, actor, note),
    }
    .map_err(|failed| Refusal::bad_request(failed.to_string()))?;
    Ok(Written {
        todo: id.to_owned(),
        event,
        follows: Vec::new(),
    })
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
    let Some(before) = suzatary_todo::todos::current(&sides.0, at, &id) else {
        return Err(Refusal::not_found(format!(
            "no todo with id {} on the chain",
            shown(&id)
        )));
    };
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
    Ok(Written {
        todo: id,
        event,
        follows: Vec::new(),
    })
}

/// One todo attached to a group or detached from it, through the function `todo update
/// --members` runs. The group's id is the written todo.
///
/// # Errors
/// The group is not on the chain, or the revision is refused, in the words a person reads.
pub fn regroup(
    sides: &Sides,
    request: &Membership,
    at: Datetime,
    actor: &str,
    writing: Writing<'_>,
) -> Result<Written, Refusal> {
    let Membership { group, member, how } = request;
    let group = todo_id(group)?.to_owned();
    let member = TodoId::new(todo_id(member)?).map_err(|e| Refusal::bad_request(e.to_string()))?;
    let (add, remove) = match how {
        Attachment::Attach => (vec![Edge::to(member)], Vec::new()),
        Attachment::Detach => (Vec::new(), vec![Referent::Here(member)]),
    };
    let event = recomposed(sides, &group, &add, &remove, at, actor, writing)?;
    Ok(Written {
        todo: group,
        event,
        follows: Vec::new(),
    })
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
) -> Result<TodoEvent, Refusal> {
    let Some(parent) = suzatary_todo::todos::current(&sides.0, at, group) else {
        return Err(Refusal::not_found(format!(
            "no todo with id {} on the chain",
            shown(group)
        )));
    };
    let believed =
        Believed::of(sides, at, writing.untrusted).map_err(|e| Refusal::internal(e.to_string()))?;
    members::recompose(
        &parent,
        add,
        remove,
        &Patch::Keep,
        &believed.stores(),
        at,
        actor,
    )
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
