//! What a writer does with the entries of a todo (SPEC §4, `EntryRevised`): the one builder of the
//! event, which `todo note` and a tapped card both call.

use prodrome_dag::registers::fold;
use prodrome_data::event::{Hash, TodoId};
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::instant_of;
use prodrome_reading::fold::read;
use prodrome_todo::event::{EntryKind, EntryState, Word as _, mk_entry_revised};
use sha2::{Digest as _, Sha256};
use suzatary_base::capability::{Datetime, Entropy};
use suzatary_base::refusal::{Refusal, shown};

use crate::context::holding;
use crate::record::{MarkupSource, Sides, TodoEvent};

/// One act on the entries of a todo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Noting {
    /// A new entry under `id`.
    Record {
        id: Hash,
        kind: EntryKind,
        words: MarkupSource,
    },
    /// New words, and a kind, for an entry in force.
    Revise {
        id: Hash,
        kind: EntryKind,
        words: MarkupSource,
    },
    /// An entry in force no longer reaches the todos below.
    Retire { id: Hash },
}

impl Noting {
    /// The entry this act is about.
    #[must_use]
    pub fn entry(&self) -> Hash {
        match self {
            Self::Record { id, .. } | Self::Revise { id, .. } | Self::Retire { id } => *id,
        }
    }
}

/// An id that nobody can guess, for an entry that a person writes.
pub fn drawn(entropy: &dyn Entropy) -> Result<Hash, String> {
    let mut bytes = [0_u8; 32];
    entropy.fill(&mut bytes)?;
    Ok(Hash::of_digest(bytes))
}

/// The id a card gives a new entry: the same words of the same kind on the same todo name one
/// entry, so a card that runs twice writes one.
#[must_use]
pub fn derived(todo: &str, kind: EntryKind, words: &str) -> Hash {
    let mut sum = Sha256::new();
    for part in [todo, kind.as_str(), words] {
        sum.update(part.len().to_le_bytes());
        sum.update(part.as_bytes());
    }
    Hash::of_digest(sum.finalize().into())
}

/// The event that carries out `noting` on `todo`, against the chain as `sides` holds it. An
/// entry that a revision or a retirement names must be in force, so a mistyped name starts no entry.
pub fn revision(
    sides: &Sides,
    untrusted: &Untrusted,
    todo: &str,
    noting: &Noting,
    at: Datetime,
    actor: &str,
) -> Result<TodoEvent, Refusal> {
    let id = TodoId::new(todo).map_err(|failed| Refusal::bad_request(failed.to_string()))?;
    let state = fold(&sides.0);
    let stream = holding(&state, &id)
        .and_then(|prodrome| prodrome.get(&id))
        .ok_or_else(|| Refusal::no_todo(todo))?;
    let held = read(stream, Some(instant_of(at)), untrusted).entries_in_force();
    let in_force = |entry: &Hash| {
        held.iter().find(|held| held.id == *entry).ok_or_else(|| {
            Refusal::not_found(format!("{} holds no entry {entry} in force", shown(todo)))
        })
    };
    let (entry, kind, words, state) = match noting {
        Noting::Record { id, kind, words } => (*id, *kind, words.as_str(), EntryState::InForce),
        Noting::Revise { id, kind, words } => {
            in_force(id)?;
            (*id, *kind, words.as_str(), EntryState::InForce)
        }
        Noting::Retire { id } => {
            let before = in_force(id)?;
            (*id, before.kind, before.words.as_str(), EntryState::Retired)
        }
    };
    mk_entry_revised(
        todo,
        at,
        actor,
        entry,
        kind.as_str(),
        words,
        state.as_str(),
        "",
    )
    .map_err(|failed| Refusal::bad_request(failed.to_string()))
}
