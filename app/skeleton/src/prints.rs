//! The literals a replica of a skeleton holds, by the name of the object each prints.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::Hash;

/// Literals held by name. The caller admitted each against its name (the tab hashes every literal
/// on arrival), so nothing here hashes again.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prints {
    held: BTreeMap<Hash, String>,
    /// Moves with each change of what is held.
    moves: u32,
}

impl Prints {
    /// `add` held and `drop` let go.
    pub fn hold(&mut self, add: impl IntoIterator<Item = (Hash, String)>, drop: &BTreeSet<Hash>) {
        let mut moved = false;
        for (name, literal) in add {
            moved |= self.held.insert(name, literal).is_none();
        }
        for name in drop {
            moved |= self.held.remove(name).is_some();
        }
        if moved {
            self.moves = self.moves.wrapping_add(1);
        }
    }

    #[must_use]
    pub fn get(&self, name: &Hash) -> Option<&str> {
        self.held.get(name).map(String::as_str)
    }

    pub fn names(&self) -> impl Iterator<Item = &Hash> {
        self.held.keys()
    }

    #[must_use]
    pub fn moves(&self) -> u32 {
        self.moves
    }
}
