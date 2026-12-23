//! A situation's record and its level: the one place a level is written over a todo's record,
//! whether the writer is the API or a card the owner taps.

use prodrome_data::event::TodoId;
use prodrome_data::instant::instant_of;
use prodrome_data::policy::Untrusted;
use prodrome_reading::groups;
use prodrome_term::term::Term;
use suzatary_base::capability::{Datetime, Typeset};
use suzatary_base::refusal::{Refusal, shown};
use suzatary_base::zone::Moment;
use suzatary_record::level::Level;
use suzatary_record::record::{Authored, Sides, TodoEvent};
use suzatary_record::role::SITUATION;
use suzatary_record::todo::{Patch, TodoFields, TodoPatch};

use suzatary_signatures::believed::Believed;
use suzatary_todo::authoring::{self, NewTodo};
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

/// A situation as a level write finds it: its record, and each candidate of its spec in force.
/// The record alone is stale, since a revision of the spec leaves the record.
pub struct Situation {
    record: Authored,
    specs: Vec<Term>,
}

impl Situation {
    /// `todo` at `at` under `untrusted`, or none where the chain holds no record of it.
    ///
    /// # Errors
    /// The chain does not fold.
    pub fn read(
        sides: &Sides,
        todo: &TodoId,
        at: Datetime,
        untrusted: &Untrusted,
    ) -> Result<Option<Situation>, Refusal> {
        let mut believed = Believed::of(sides, at, untrusted)
            .map_err(|failed| Refusal::internal(failed.to_string()))?;
        let specs = believed.specs.remove(todo).unwrap_or_default();
        let specs = specs
            .iter()
            .map(|spec| groups::in_force(spec, instant_of(at)).clone())
            .collect();
        Ok(believed
            .record(todo)
            .cloned()
            .map(|record| Situation { record, specs }))
    }

    /// The spec this situation takes at `level`.
    ///
    /// # Errors
    /// As [`Level::over`].
    pub fn at_level(&self, level: &Level) -> Result<Term, Refusal> {
        level.over(self.record.todo.as_str(), &self.specs)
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
        record.todo.as_str(),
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
    let TodoEvent::Authored(record) = authoring::build_todo(new, now, actor, waits, typeset)?
    else {
        return Err(Refusal::internal("an authored todo is an Authored event"));
    };
    levelled(&record, level, now.at, actor)
}

/// `before`, a situation, at a new `level` for the reason `why`.
///
/// # Errors
/// `before` is not a situation, or the level or the reason is refused.
pub fn set_level(
    before: &Situation,
    level: &Level,
    why: &str,
    now: Moment,
    actor: &str,
    waits: &Waits,
    typeset: &dyn Typeset,
) -> Result<TodoEvent, Refusal> {
    let mut record = before.record.clone();
    if !record.payload.is_situation() {
        return Err(Refusal::bad_request(format!(
            "{} is not a situation, so it has no level to set",
            shown(record.todo.as_str())
        )));
    }
    record.payload.spec = before.at_level(level)?;
    authoring::update_todo(
        &record,
        &TodoPatch {
            rationale: Patch::Set(why.to_owned()),
            ..TodoPatch::default()
        },
        now,
        actor,
        waits,
        "",
        typeset,
    )
}
