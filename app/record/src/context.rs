//! The context of a todo as a model reads it: the entries in force of the todo and of each group
//! and situation above it, nearest first (SPEC §6, "The context of a todo").

use std::collections::{BTreeMap, BTreeSet};

use crate::record::{Folded, Sides, TodoEvent};
use prodrome_data::event::{Hash, TodoId};
use prodrome_data::fold::Product;
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::{Prodrome as Store, Stores, instant_of};
use prodrome_json::FromJson;
use prodrome_reading::context::{context, cut};
use prodrome_reading::fold::{read, specs};
use prodrome_reading::groups::Groups;
use prodrome_todo::event::{Entry, EntryKind};
use prodrome_todo::todo::Kind as Register;
use serde::{Deserialize, Serialize};
use suzatary_base::capability::Datetime;
use ts_rs::TS;

use prodrome_dag::registers::{Prodrome, fold};

/// What the entries of a context may spend, in bytes of words: the root's entries go first.
pub const BUDGET: usize = 4 * 1024;

/// One entry that reaches a todo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub struct Reaching {
    /// The length of the shortest way up from the todo to the ancestor, 0 for the todo itself.
    pub distance: u32,
    /// The todo that holds the entry: the todo, a group above it or a situation its effects move.
    pub ancestor: String,
    /// The entry's name, which `todo note --entry` takes.
    pub entry: String,
    pub kind: Kind,
    /// Typst markup, as its writer wrote it.
    pub words: String,
    pub standing: EntryStanding,
}

/// What an entry is: the library's [`EntryKind`] as the wire spells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Note,
    Decision,
    Rule,
}

impl From<EntryKind> for Kind {
    fn from(kind: EntryKind) -> Self {
        match kind {
            EntryKind::Note => Kind::Note,
            EntryKind::Decision => Kind::Decision,
            EntryKind::Rule => Kind::Rule,
        }
    }
}

/// Whether one write says what an entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[serde(rename_all = "snake_case")]
pub enum EntryStanding {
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
    let home = Store::Legacy;
    let groups = Groups::of(
        &Stores::new(),
        terms
            .iter()
            .filter_map(|(id, candidates)| Some(((home.clone(), id.clone()), candidates.first()?))),
    );
    let reached = cut(
        context(&groups, &home, prodrome, todo, now, untrusted),
        BUDGET,
    );
    let conflicted: BTreeSet<(TodoId, Hash)> = reached
        .iter()
        .map(|(_, ancestor, _)| ancestor)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .flat_map(|ancestor| {
            let stream = prodrome.get(ancestor).map_or(&[][..], Vec::as_slice);
            read(stream, Some(now), untrusted)
                .conflicts()
                .into_keys()
                .filter_map(|register| match register {
                    Register::Entry(entry) => Some((ancestor.clone(), entry)),
                    Register::State | Register::Spec | Register::Content | Register::Effects => {
                        None
                    }
                })
                .collect::<Vec<_>>()
        })
        .collect();
    reached
        .into_iter()
        .map(|(distance, ancestor, entry)| {
            let standing = standing(conflicted.contains(&(ancestor.clone(), entry.id)));
            reaching(distance, &ancestor, &entry, standing)
        })
        .collect()
}

/// The entries each todo of the chain holds itself at `at`, for the todos that hold any: what a
/// group's heading draws. The entries are not cut to [`BUDGET`], which bounds what a model reads.
#[must_use]
pub fn own(sides: &Sides, untrusted: &Untrusted, at: Datetime) -> BTreeMap<String, Vec<Reaching>> {
    let now = instant_of(at);
    let state = fold(&sides.0);
    state
        .prodromes()
        .values()
        .flat_map(|prodrome| prodrome.iter())
        .filter_map(|(todo, stream)| {
            let registers = read(stream, Some(now), untrusted);
            let conflicts = registers.conflicts();
            let held: Vec<Reaching> = registers
                .entries_in_force()
                .iter()
                .map(|entry| {
                    reaching(
                        0,
                        todo,
                        entry,
                        standing(conflicts.contains_key(&Register::Entry(entry.id))),
                    )
                })
                .collect();
            (!held.is_empty()).then(|| (todo.as_str().to_owned(), held))
        })
        .collect()
}

fn standing(conflicted: bool) -> EntryStanding {
    if conflicted {
        EntryStanding::Conflict
    } else {
        EntryStanding::InForce
    }
}

fn reaching(
    distance: usize,
    ancestor: &TodoId,
    entry: &Entry,
    standing: EntryStanding,
) -> Reaching {
    Reaching {
        distance: u32::try_from(distance).unwrap_or(u32::MAX),
        ancestor: ancestor.as_str().to_owned(),
        entry: entry.id.to_hex(),
        kind: entry.kind.into(),
        words: entry.words.as_str().to_owned(),
        standing,
    }
}
