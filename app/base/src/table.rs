use std::collections::BTreeSet;
use std::convert::Infallible;
use std::sync::{Mutex, MutexGuard, PoisonError};

use prodrome_memo::{Cache, Evict, Finding, Keep, Key, Lookup, Lru};

/// A tabulation of a pure function in memory: the Prodrome's
/// [`memo::Cache`](prodrome_memo::Cache), shared by threads. By default the least recently used
/// key goes first; under [`Keep`] keys go only by [`Table::retain`].
///
/// It means the function it tabulates (`memo f = f`): no entry is a source of truth.
/// A key that holds two values is a finding; the table computes again and never chooses.
#[derive(Debug)]
pub struct Table<V, E = Lru>(Mutex<Cache<V, E>>);

impl<V: Clone + Eq> Table<V> {
    #[must_use]
    pub fn new(capacity: usize) -> Table<V> {
        Table(Mutex::new(Cache::new(Lru::new(capacity))))
    }
}

impl<V> Default for Table<V, Keep> {
    fn default() -> Self {
        Table(Mutex::default())
    }
}

impl<V: Clone + Eq, E: Evict> Table<V, E> {
    pub fn kept(&self, key: &Key) -> Option<V> {
        match self.held().get(key) {
            Lookup::Hit(value) => Some(value),
            Lookup::Miss | Lookup::Finding(_) => None,
        }
    }

    /// # Errors
    /// A [`Finding`] when `key` already held another value; `kept` then answers nothing for it.
    pub fn keep(&self, key: Key, value: V) -> Result<(), Finding> {
        self.held().insert(key, value)
    }

    /// Forget what `key` keeps, the value or a finding's two.
    pub fn forget(&self, key: &Key) {
        self.held().remove(key);
    }

    /// Forget every key but `keys`.
    pub fn retain(&self, keys: &BTreeSet<Key>) {
        let mut held = self.held();
        let gone: Vec<Key> = held.keys().filter(|key| !keys.contains(key)).collect();
        for key in &gone {
            held.remove(key);
        }
    }

    pub fn findings(&self) -> Vec<Finding> {
        self.held().findings()
    }

    /// `computed`'s value, which `key` names: the kept one, or computed now (outside the lock, so
    /// one slow computation holds up no other key) and kept.
    pub fn through(&self, key: Key, computed: impl FnOnce() -> V) -> V {
        let Ok(value) = self.attempt(key, || Ok::<V, Infallible>(computed()));
        value
    }

    /// [`Table::through`] of a computation that may fail.
    ///
    /// # Errors
    /// `computed`'s own, which is not kept: the next call computes again.
    pub fn attempt<X>(&self, key: Key, computed: impl FnOnce() -> Result<V, X>) -> Result<V, X> {
        if let Some(kept) = self.kept(&key) {
            return Ok(kept);
        }
        let value = computed()?;
        // A finding is held by the cache as evidence; `kept` then answers nothing for it.
        let _ = self.keep(key, value.clone());
        Ok(value)
    }

    fn held(&self) -> MutexGuard<'_, Cache<V, E>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prodrome_memo::name;
    use proptest::prelude::*;

    #[derive(Debug, Clone)]
    enum Act {
        Ask(u8),
        Forget(u8),
        Retain(BTreeSet<u8>),
    }

    fn acts() -> impl Strategy<Value = Vec<Act>> {
        let act = prop_oneof![
            6 => (0u8..8).prop_map(Act::Ask),
            1 => (0u8..8).prop_map(Act::Forget),
            1 => prop::collection::btree_set(0u8..8, 0..8).prop_map(Act::Retain),
        ];
        prop::collection::vec(act, 1..40)
    }

    fn key(argument: u8) -> Key {
        Key {
            function: name(b"f", []),
            argument: name(&[argument], []),
        }
    }

    /// Odd arguments fail.
    fn f(argument: u8) -> Result<u32, u8> {
        if argument % 2 == 1 {
            Err(argument)
        } else {
            Ok(u32::from(argument) * 7)
        }
    }

    fn follows<E: Evict>(table: &Table<u32, E>, acts: &[Act]) -> Result<(), TestCaseError> {
        for act in acts {
            match act {
                Act::Ask(argument) => {
                    prop_assert_eq!(table.attempt(key(*argument), || f(*argument)), f(*argument));
                }
                Act::Forget(argument) => {
                    table.forget(&key(*argument));
                    prop_assert_eq!(table.kept(&key(*argument)), None);
                }
                Act::Retain(arguments) => {
                    let keys = arguments.iter().copied().map(key).collect();
                    table.retain(&keys);
                    for argument in (0..8).filter(|argument| !arguments.contains(argument)) {
                        prop_assert_eq!(table.kept(&key(argument)), None);
                    }
                }
            }
        }
        prop_assert!(table.findings().is_empty());
        Ok(())
    }

    proptest! {
        /// Law (`memo f = f`): whatever was asked, forgotten or dropped before, the kept answer
        /// is the computed one, a failure is computed again, and a forgotten key keeps nothing.
        #[test]
        fn a_kept_reading_is_the_reading_computed_again(acts in acts(), capacity in 0usize..6) {
            follows(&Table::new(capacity), &acts)?;
            follows(&Table::<u32, Keep>::default(), &acts)?;
        }
    }
}
