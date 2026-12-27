//! A situation's record and its level: the one place a level is written over a todo's record,
//! whether the writer is the API or a card the owner taps.

use suzatary_base::capability::{Datetime, Typeset};
use suzatary_base::refusal::{Refusal, shown};
use suzatary_base::zone::Moment;
use suzatary_record::level::Level;
use suzatary_record::record::{Authored, TodoEvent, authored_of};
use suzatary_record::role::SITUATION;
use suzatary_record::todo::TodoFields;

use suzatary_todo::authoring::{self, NewTodo};
use suzatary_todo::held::Held;
use suzatary_todo::waits::Waits;

/// The fields of a new situation: its title, and `why` as the reason for its level.
#[must_use]
pub fn fields(title: &str, why: &str) -> TodoFields {
    TodoFields {
        body: title.to_owned(),
        rationale: why.to_owned(),
        kind: SITUATION.to_owned(),
        category: String::new(),
        price: None,
        detail: String::new(),
        waiting_on: String::new(),
    }
}

/// `record`, a new situation's, with `level` as its term.
///
/// # Errors
/// The record is refused.
pub fn levelled(
    record: &Authored,
    level: &Level,
    at: Datetime,
    actor: &str,
) -> Result<TodoEvent, Refusal> {
    let spec = level.over(
        record.header.todo.as_str(),
        std::slice::from_ref(&record.payload.spec),
    )?;
    authoring::respecified(record, spec, at, actor, "")
}

/// A new situation, `new` with the fields of [`fields`], at `level`.
pub fn build(
    new: &NewTodo,
    level: &Level,
    now: Moment,
    actor: &str,
    waits: &Waits,
    typeset: &dyn Typeset,
) -> Result<TodoEvent, Refusal> {
    let built = authoring::build_todo(new, now, actor, waits, typeset)?;
    let Some(record) = authored_of(&built) else {
        return Err(Refusal::internal("an authored todo is an Authored event"));
    };
    levelled(&record, level, now.at, actor)
}

/// Why a todo that is not a goal takes no level.
#[must_use]
pub fn no_level(todo: &str) -> Refusal {
    Refusal::bad_request(format!(
        "{} is a todo and not a goal, and only a goal has a level to set",
        shown(todo)
    ))
}

/// `before`, a situation, at a new `level` for the reason `why`.
///
/// # Errors
/// `before` is not a situation, or the level or the reason is refused.
pub fn set_level(
    before: &Held,
    level: &Level,
    why: &str,
    at: Datetime,
    actor: &str,
) -> Result<TodoEvent, Refusal> {
    let mut record = before.record().clone();
    let todo = record.header.todo.as_str();
    if !record.payload.is_situation() {
        return Err(no_level(todo));
    }
    let spec = level.over(todo, before.specs())?;
    record.payload.rationale = authoring::wrap(why)?;
    authoring::respecified(&record, spec, at, actor, "")
}
