//! A value parsed once for each distinct name, then cloned.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::replica::form::Name;

/// What a load parses from names: a node's parent is another node's name, and a key is named by
/// many lines, so a clone of the first parse costs less than a parse.
pub struct Interned<V> {
    seen: RefCell<HashMap<Name, V>>,
}

impl<V> Default for Interned<V> {
    fn default() -> Self {
        Self {
            seen: RefCell::default(),
        }
    }
}

impl<V: Clone> Interned<V> {
    /// # Errors
    /// What `parse` refuses; a refusal is not kept.
    pub fn of(
        &self,
        name: &Name,
        parse: impl FnOnce(&Name) -> Result<V, String>,
    ) -> Result<V, String> {
        if let Some(value) = self.seen.borrow().get(name) {
            return Ok(value.clone());
        }
        let value = parse(name)?;
        self.seen.borrow_mut().insert(*name, value.clone());
        Ok(value)
    }
}
