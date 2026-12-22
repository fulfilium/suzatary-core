//! A situation's record and its level: the one place a level is written over a todo's record,
//! whether the writer is the API or a card the owner taps.

use prodrome_data::event::{Hash, TodoId};
use prodrome_data::instant::instant_of;
use prodrome_data::level::Likelihood;
use prodrome_data::moves::Bound;
use prodrome_data::policy::Untrusted;
use prodrome_reading::groups;
use prodrome_term::term::Term;
use prodrome_todo::event::{Effects, mk_cancelled, mk_completed};
use suzatary_base::capability::{Datetime, Typeset};
use suzatary_base::reference::{GenesisPrefix, GlobalTodo};
use suzatary_base::refusal::{Refusal, shown};
use suzatary_base::zone::Moment;
use suzatary_record::level::Level;
use suzatary_record::moves::{Unfit, in_force};
use suzatary_record::record::{Authored, Sides, TodoEvent};
use suzatary_record::role::SITUATION;
use suzatary_record::todo::{Patch, TodoFields, TodoPatch};

use suzatary_signatures::believed::{Believed, records};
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
/// The record alone is stale, since a link revises the spec and leaves the record.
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

/// How a todo ends: done, or given up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Completed,
    Cancelled,
}

impl Ending {
    fn word(self) -> &'static str {
        match self {
            Ending::Completed => "done",
            Ending::Cancelled => "cancelled",
        }
    }
}

/// Who ends a todo, where and when.
pub struct Closing<'a> {
    pub chain: &'a str,
    pub now: Moment,
    pub actor: &'a str,
    pub untrusted: &'a Untrusted,
    pub typeset: &'a dyn Typeset,
    /// The chain's home prodrome, `suzatary_signatures::chain_set::home` of its dag, which names
    /// the todo in a reason. A dag with several geneses has none.
    pub home: Option<Hash>,
}

/// The events that ending `todo` writes: the ending, and for each situation the todo moves with
/// the likelihood 1 the level the ending leaves it, where that changes the level in force. Before
/// its deadline, completing writes the done level of each move (a gain above the level in force, a
/// cost below it) and cancelling writes none. Past its deadline, either ending writes the missed
/// level of each move where it is below the level in force, so ending a missed todo never raises a
/// level. A level rests on its situation's heads and gives `done: todo:+<genesis>/<id>` or
/// `cancelled: todo:+<genesis>/<id>` as its reason: the todo by its store's genesis, the one name
/// a public store takes. Writes no level for a situation with no level a person judged, or whose
/// registers hold a conflict.
///
/// # Errors
/// An id no event mentions, or a level the record's door refuses.
pub fn ended(
    sides: &Sides,
    todo: &str,
    ending: Ending,
    note: &str,
    by: &Closing<'_>,
) -> Result<(TodoEvent, Vec<TodoEvent>), Refusal> {
    let Closing {
        chain,
        now,
        actor,
        untrusted,
        typeset,
        home,
    } = *by;
    let id = TodoId::new(todo).map_err(|failed| Refusal::bad_request(failed.to_string()))?;
    let completion = match ending {
        Ending::Completed => mk_completed(todo, now.at, actor, note),
        Ending::Cancelled => mk_cancelled(todo, now.at, actor, note),
    }
    .map_err(|failed| Refusal::bad_request(failed.to_string()))?;
    let Ok([effects]) = <[Effects; 1]>::try_from(
        in_force(&sides.0, now.at, untrusted)
            .remove(&id)
            .unwrap_or_default(),
    ) else {
        return Ok((completion, Vec::new()));
    };
    let held: Vec<(TodoId, Likelihood, Bound)> = match (&effects, ending) {
        (Effects::Open { moves }, Ending::Completed) => moves
            .iter()
            .map(|(situation, done)| (situation.clone(), done.likelihood, done.bound))
            .collect(),
        (Effects::Due { deadline, moves }, _) if *deadline < now.at => moves
            .iter()
            .map(|(situation, outcome)| {
                let missed = Bound::AtMost {
                    level: outcome.missed(),
                };
                (situation.clone(), outcome.done().likelihood, missed)
            })
            .collect(),
        (Effects::Due { moves, .. }, Ending::Completed) => moves
            .iter()
            .map(|(situation, outcome)| {
                let done = outcome.done();
                (situation.clone(), done.likelihood, done.bound)
            })
            .collect(),
        (Effects::Open { .. } | Effects::Due { .. }, Ending::Cancelled) => Vec::new(),
    };
    if held.is_empty() {
        return Ok((completion, Vec::new()));
    }
    let waits = Waits::of(chain, sides, now.at, untrusted)?;
    let genesis = home
        .as_ref()
        .map(GenesisPrefix::whole)
        .ok_or_else(|| Refusal::internal("the chain holds no single genesis to name a todo by"))?;
    let why = format!("{}: {}", ending.word(), GlobalTodo { genesis, id });
    let mut levels = Vec::new();
    for (situation, likelihood, bound) in held {
        if likelihood != Likelihood::CERTAIN {
            continue;
        }
        let candidates = records(&sides.0, now.at)
            .remove(&situation)
            .unwrap_or_default();
        let Ok([record]) = <[Authored; 1]>::try_from(candidates) else {
            continue;
        };
        let Some(before) = Situation::read(sides, &situation, now.at, untrusted)? else {
            continue;
        };
        let [spec] = before.specs.as_slice() else {
            continue;
        };
        let Some(value) = Level::judged(spec) else {
            continue;
        };
        let (target, changes) = match bound {
            Bound::AtLeast { level } => (level.get(), level.get() > value),
            Bound::AtMost { level } => (level.get(), level.get() < value),
        };
        if !changes || Unfit::of(Some(&record)).is_some() {
            continue;
        }
        levels.push(set_level(
            &before,
            &Level::new(target)?,
            &why,
            now,
            actor,
            &waits,
            typeset,
        )?);
    }
    Ok((completion, levels))
}
