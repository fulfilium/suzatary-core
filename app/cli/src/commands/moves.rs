//! `suzatary todo update --moves` and `--due`: the one write that revises a todo's moves, whose
//! text `suzatary_record::moves::text` parses; and `--percent`, the write of a todo's own course.

use suzatary_api::authored;
use suzatary_record::moves::{Due, MoveEdit, Moving};
use suzatary_signatures::signatures::Signers;

use super::todo::{writing, written_by};
use crate::instance::{ChainDir, Instance};

/// What the flags `--moves` and `--due` say of `todo`.
#[must_use]
pub fn moving(todo: String, edits: Vec<MoveEdit>, due: Option<Due>) -> Moving {
    Moving {
        todo,
        edits,
        due: due.into(),
        why: String::new(),
    }
}

/// The writes of what `todo` does for its goals and of its deadline, under the chain's write lock.
pub fn moved(
    instance: &Instance,
    chain: &ChainDir,
    keys: &Signers,
    actor: &str,
    todo: String,
    edits: Vec<MoveEdit>,
    due: Option<Due>,
) -> anyhow::Result<()> {
    let moving = moving(todo, edits, due);
    written_by(chain, keys, actor, |sides, now| {
        authored::revise_moves(sides, &moving, now, actor, writing(instance, chain))
    })
}

/// The write that gives `todo` the own percent `percent`, under the chain's write lock.
pub fn percent(
    instance: &Instance,
    chain: &ChainDir,
    actor: Option<&str>,
    todo: &str,
    percent: u8,
    why: &str,
) -> anyhow::Result<()> {
    let actor = &super::todo::named(chain, actor)?;
    written_by(chain, &instance.signers(), actor, |sides, now| {
        authored::percent(
            sides,
            todo,
            percent,
            why,
            now,
            actor,
            writing(instance, chain),
        )
    })
}
