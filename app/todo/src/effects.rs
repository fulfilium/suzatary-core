//! Edits of a todo's effects that the Prodrome does not have yet.

use std::collections::BTreeSet;

use prodrome_data::event::TodoId;
use prodrome_todo::event::Effects;

/// `effects` with no move of a goal of `leaving`.
pub(crate) fn without(effects: Effects, leaving: &BTreeSet<TodoId>) -> Effects {
    match effects {
        Effects::Open { mut moves } => {
            moves.retain(|goal, _| !leaving.contains(goal));
            Effects::Open { moves }
        }
        Effects::Due {
            deadline,
            mut moves,
        } => {
            moves.retain(|goal, _| !leaving.contains(goal));
            Effects::Due { deadline, moves }
        }
    }
}

/// `effects` with no deadline: each goal keeps what the todo does for it once it is done.
pub(crate) fn undated(effects: Effects) -> Effects {
    match effects {
        Effects::Open { moves } => Effects::Open { moves },
        Effects::Due { moves, .. } => Effects::Open {
            moves: moves
                .into_iter()
                .map(|(goal, outcome)| (goal, outcome.done()))
                .collect(),
        },
    }
}
