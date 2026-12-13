//! The context of a todo as a model reads it: the entries in force of the todo and of each group
//! and situation above it, nearest first (SPEC §6, "The context of a todo").

use std::collections::BTreeSet;

use crate::record::{Folded, Sides, TodoEvent};
use prodrome_data::event::{Hash, TodoId};
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::instant_of;
use prodrome_reading::context::{context, cut};
use prodrome_reading::fold::{read, specs};
use prodrome_reading::groups::Groups;
use serde::Serialize;
use suzatary_base::capability::Datetime;

use prodrome_dag::registers::{Prodrome, fold};
use prodrome_todo::event::Word as _;

/// What the entries of a context may spend, in bytes of words: the root's entries go first.
pub const BUDGET: usize = 4 * 1024;

/// One entry that reaches a todo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reaching {
    /// The length of the shortest way up from the todo to the ancestor, 0 for the todo itself.
    pub distance: usize,
    /// The todo that holds the entry: the todo, a group above it or a situation its effects move.
    pub ancestor: String,
    /// The entry's name, which `todo note --entry` takes.
    pub entry: String,
    /// `note`, `decision` or `rule`.
    pub kind: &'static str,
    /// Typst markup, as its writer wrote it.
    pub words: String,
    pub standing: Standing,
}

/// Whether one write says what an entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    InForce,
    /// Two writes to the entry that neither follows: each is a candidate, and the next write to
    /// the entry settles it.
    Conflict,
}

/// The prodrome of the folded chain that holds `todo`.
pub(crate) fn holding<'a>(state: &'a Folded, todo: &TodoId) -> Option<&'a Prodrome<TodoEvent>> {
    state
        .prodromes()
        .values()
        .find(|prodrome| prodrome.contains_key(todo))
}

/// The context of `todo` at `at`, cut to [`BUDGET`]. A todo that the chain does not hold has none.
#[must_use]
pub fn of(sides: &Sides, untrusted: &Untrusted, todo: &TodoId, at: Datetime) -> Vec<Reaching> {
    let state = fold(&sides.0);
    let Some(prodrome) = holding(&state, todo) else {
        return Vec::new();
    };
    let now = instant_of(at);
    let terms = specs(prodrome, now, untrusted);
    let groups = Groups::of(
        terms
            .iter()
            .filter_map(|(id, candidates)| Some((id.clone(), candidates.first()?))),
    );
    let reached = cut(context(&groups, prodrome, todo, now, untrusted), BUDGET);
    let conflicted: BTreeSet<(TodoId, Hash)> = reached
        .iter()
        .map(|(_, ancestor, _)| ancestor)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .flat_map(|ancestor| {
            let stream = prodrome.get(ancestor).map_or(&[][..], Vec::as_slice);
            read(stream, Some(now), untrusted)
                .entry_conflicts()
                .into_keys()
                .map(|entry| (ancestor.clone(), entry))
                .collect::<Vec<_>>()
        })
        .collect();
    reached
        .into_iter()
        .map(|(distance, ancestor, entry)| Reaching {
            distance,
            standing: if conflicted.contains(&(ancestor.clone(), entry.id)) {
                Standing::Conflict
            } else {
                Standing::InForce
            },
            ancestor: ancestor.as_str().to_owned(),
            entry: entry.id.to_hex(),
            kind: entry.kind.as_str(),
            words: entry.words.as_str().to_owned(),
        })
        .collect()
}
