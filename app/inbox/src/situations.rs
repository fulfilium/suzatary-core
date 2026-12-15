//! A situation's record and its level: the one place a `Flat(level)` is written over a todo's
//! record, whether the writer is the API or a card the owner taps.

use prodrome_data::event::{Hash, TodoId};
use prodrome_data::level::Likelihood;
use prodrome_data::moves::Bound;
use prodrome_data::policy::Untrusted;
use prodrome_term::term::{KernelF, TermF};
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

use suzatary_signatures::believed::records;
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
    if !before.payload.is_situation() {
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
/// a public store takes. Writes no level for a situation that is not a level a person judged, or
/// whose register holds a conflict.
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
        let Ok([before]) = <[Authored; 1]>::try_from(candidates) else {
            continue;
        };
        let TermF::Kernel(KernelF::Flat { value }) = before.payload.spec.out() else {
            continue;
        };
        let (target, changes) = match bound {
            Bound::AtLeast { level } => (level.get(), level.get() > *value),
            Bound::AtMost { level } => (level.get(), level.get() < *value),
        };
        if changes && Unfit::of(Some(&before)).is_none() {
            levels.push(set_level(
                &before,
                Level::new(target)?,
                &why,
                now,
                actor,
                &waits,
                typeset,
            )?);
        }
    }
    Ok((completion, levels))
}
