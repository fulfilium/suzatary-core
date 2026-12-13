//! `suzatary todo update --moves` and `--due`: the one write that revises a todo's moves, whose
//! text `suzatary_record::moves::text` parses.

use suzatary_api::authored;
use suzatary_record::moves::{Due, MoveEdit, Moving};
use suzatary_signatures::signatures::Signers;

use super::todo::{writing, written_by};
use crate::instance::{ChainDir, Instance};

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
        why: String::new(),
    };
    written_by(chain, keys, actor, |sides, now| {
        authored::revise_moves(sides, &moving, now, actor, writing(instance, chain))
    })
}
