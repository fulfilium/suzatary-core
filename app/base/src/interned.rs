use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;

/// A clone of a value costs less than parsing it again: a node's parent is another node's name,
/// and one key is named by many lines.
pub struct Interned<K, V> {
    seen: RefCell<HashMap<K, V>>,
}

impl<K, V> Default for Interned<K, V> {
    fn default() -> Self {
        Self {
            seen: RefCell::default(),
        }
    }
}

impl<K: Hash + Eq + Copy, V: Clone> Interned<K, V> {
    /// # Errors
    /// What `parse` refuses; a refusal is not kept.
    pub fn of<E>(&self, key: &K, parse: impl FnOnce(&K) -> Result<V, E>) -> Result<V, E> {
        if let Some(value) = self.seen.borrow().get(key) {
            return Ok(value.clone());
        }
        let value = parse(key)?;
        self.seen.borrow_mut().insert(*key, value.clone());
        Ok(value)
    }
}
