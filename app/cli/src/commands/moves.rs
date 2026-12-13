//! `suzatary todo update --moves` and `--due`: the door's text, parsed once into the stored types,
//! and the one write that revises a todo's moves.
//!
//! A term is `+<situation>=<level>` for a floor, `+<situation><=<level>` for a cap, each with
//! `/<missed>` for the level once the deadline has passed and `@<likelihood>` for how likely the
//! move is (1 when absent); `-<situation>` drops a move. Terms are comma-separated:
//! `+s=0.9@0.8,+t<=0.4/1,-u`.

use prodrome_data::event::TodoId;
use prodrome_data::level::{Level, Likelihood};
use prodrome_data::moves::{Bound, Move, mk_outcome};
use suzatary_api::authored;
use suzatary_record::moves::{Due, Given, MoveEdit, Moving};
use suzatary_signatures::signatures::Signers;

use super::todo::{writing, written_by};
use crate::instance::{ChainDir, Instance};

/// One term of `--moves`.
pub fn move_edit(text: &str) -> Result<MoveEdit, String> {
    let fail = |why: String| format!("{text:?}: {why}");
    if let Some(situation) = text.strip_prefix('-') {
        return Ok(MoveEdit::Drop(situation_id(situation).map_err(fail)?));
    }
    let Some(set) = text.strip_prefix('+') else {
        return Err(fail(
            "start it with + to move a situation or - to drop a move".to_owned(),
        ));
    };
    let (set, likelihood) = match set.split_once('@') {
        Some((set, likelihood)) => (
            set,
            number(likelihood).and_then(likelihood_of).map_err(fail)?,
        ),
        None => (set, Likelihood::CERTAIN),
    };
    let (set, missed) = match set.split_once('/') {
        Some((set, missed)) => (set, Some(number(missed).and_then(level).map_err(fail)?)),
        None => (set, None),
    };
    let (situation, done, cap) = if let Some((situation, done)) = set.split_once("<=") {
        (situation, done, true)
    } else if let Some((situation, done)) = set.split_once('=') {
        (situation, done, false)
    } else {
        return Err(fail(
            "name a level with = (a floor) or <= (a cap)".to_owned(),
        ));
    };
    let level = number(done).and_then(level).map_err(fail)?;
    let bound = if cap {
        Bound::AtMost { level }
    } else {
        Bound::AtLeast { level }
    };
    let done = Move { bound, likelihood };
    let given = match missed {
        None => Given::Done(done),
        Some(missed) => Given::ByDeadline(mk_outcome(done, missed).map_err(|e| fail(e.0))?),
    };
    Ok(MoveEdit::Set(situation_id(situation).map_err(fail)?, given))
}

/// `--due`: a day, or `none`.
pub fn due(text: &str) -> Result<Due, String> {
    if text == "none" {
        return Ok(Due::Never);
    }
    suzatary_base::day::parse_day(text)
        .map(Due::Day)
        .map_err(|failed| format!("{text:?}: {failed}, or none"))
}

fn situation_id(text: &str) -> Result<TodoId, String> {
    TodoId::new(text).map_err(|e| e.to_string())
}

fn number(text: &str) -> Result<f64, String> {
    text.parse()
        .map_err(|e| format!("{text:?} is no number: {e}"))
}

fn level(number: f64) -> Result<Level, String> {
    Level::new(number).map_err(|e| e.0)
}

fn likelihood_of(number: f64) -> Result<Likelihood, String> {
    Likelihood::new(number).map_err(|e| e.0)
}

/// One `EffectsRevised` of `todo`, under the chain's write lock.
pub fn moved(
    instance: &Instance,
    chain: &ChainDir,
    keys: &Signers,
    actor: &str,
    todo: String,
    edits: Vec<MoveEdit>,
    due: Option<Due>,
) -> anyhow::Result<()> {
    let moving = Moving {
        todo,
        edits,
        due: due.into(),
    };
    written_by(chain, keys, actor, |sides, now| {
        authored::revise_moves(sides, &moving, now, actor, writing(instance, chain))
    })
}
