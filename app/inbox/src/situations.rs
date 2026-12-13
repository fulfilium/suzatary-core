//! A situation's record and its level: the one place a `Flat(level)` is written over a todo's
//! record, whether the writer is the API or a card the owner taps.

use suzatary_base::capability::{Datetime, Typeset};
use suzatary_base::refusal::{Refusal, shown};
use suzatary_base::zone::Moment;
use suzatary_record::level::Level;
use suzatary_record::record::{Authored, TodoEvent};
use suzatary_record::role::{Role, SITUATION};
use suzatary_record::todo::{Patch, Price, TodoFields, TodoPatch};

use suzatary_todo::authoring::{self, NewTodo};
use suzatary_todo::waits::Waits;

/// The price a situation's record is built with, before its term is replaced by `Flat(level)`:
/// the one door builds a todo from a price and no price form is a bare level.
const CARRIED: Price = Price::Flat { percent: 50 };

/// The fields of a new situation: its title, and `why` as the reason for its level.
#[must_use]
pub fn fields(title: &str, why: &str) -> TodoFields {
    TodoFields {
        body: title.to_owned(),
        rationale: why.to_owned(),
        kind: SITUATION.to_owned(),
        category: String::new(),
        price: CARRIED,
        detail: String::new(),
        waiting_on: String::new(),
    }
}

/// `record` with `level` as its whole term: a situation's term is `Flat(level)` exactly.
pub fn levelled(
    record: &Authored,
    level: Level,
    at: Datetime,
    actor: &str,
) -> Result<TodoEvent, Refusal> {
    authoring::respecified(record, level.into_term(), at, actor, "")
}

/// A new situation, `new` with the fields of [`fields`], at `level`.
pub fn build(
    new: &NewTodo,
    level: Level,
    now: Moment,
    actor: &str,
    waits: &Waits,
    typeset: &dyn Typeset,
) -> Result<TodoEvent, Refusal> {
    let TodoEvent::Authored(record) = authoring::build_todo(new, now, actor, waits, typeset)?
    else {
        return Err(Refusal::internal("an authored todo is an Authored event"));
    };
    levelled(&record, level, now.at, actor)
}

/// `before`, a situation, at a new `level` for the reason `why`.
///
/// # Errors
/// `before` is not a situation, or the reason is refused.
pub fn set_level(
    before: &Authored,
    level: Level,
    why: &str,
    now: Moment,
    actor: &str,
    waits: &Waits,
    typeset: &dyn Typeset,
) -> Result<TodoEvent, Refusal> {
    if before.payload.role() != Role::Situation {
        return Err(Refusal::bad_request(format!(
            "{} is not a situation, so it has no level to set",
            shown(before.todo.as_str())
        )));
    }
    let TodoEvent::Authored(reasoned) = authoring::update_todo(
        before,
        &TodoPatch {
            rationale: Patch::Set(why.to_owned()),
            ..TodoPatch::default()
        },
        now,
        actor,
        waits,
        "",
        typeset,
    )?
    else {
        return Err(Refusal::internal("an authored todo is an Authored event"));
    };
    levelled(&reasoned, level, now.at, actor)
}
