use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::{Doc, Gets, StoreError};

/// Documents in memory alone, for a server with no state directory of its own.
pub struct Remembered<K, T>(Mutex<BTreeMap<K, T>>);

impl<K, T> Default for Remembered<K, T> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<K, T> Remembered<K, T> {
    fn held(&self) -> MutexGuard<'_, BTreeMap<K, T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<K: Ord + Send, T: Clone + Send> Gets<K, T> for Remembered<K, T> {
    fn get(&self, key: &K) -> Result<Option<T>, StoreError> {
        Ok(self.held().get(key).cloned())
    }
}

impl<K: Ord + Clone + Send + Sync, T: Clone + Send + Sync> Doc<K, T> for Remembered<K, T> {
    fn set(&self, key: &K, value: &T) -> Result<(), StoreError> {
        self.held().insert(key.clone(), value.clone());
        Ok(())
    }

    fn remove(&self, key: &K) -> Result<(), StoreError> {
        self.held().remove(key);
        Ok(())
    }
}
