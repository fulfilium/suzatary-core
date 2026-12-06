use std::sync::{Mutex, PoisonError};

use prodrome_memo::{Cache, Evict, Lookup};

use super::{StoreError, Version};

/// `read` through `cache` (`memo f = f`) at `version`, which names all that `read` reads. Not for
/// words kept apart from the heads: an erased key leaves the heads where they stood.
pub fn memoised<V, Ev, F>(
    cache: &Mutex<Cache<V, Ev>>,
    function: &[u8],
    version: &Version,
    read: F,
) -> Result<V, StoreError>
where
    V: Clone + Eq,
    Ev: Evict,
    F: FnOnce() -> Result<V, StoreError>,
{
    let key = version.key(function);
    let hold = || cache.lock().unwrap_or_else(PoisonError::into_inner);
    if let Lookup::Hit(value) = hold().get(&key) {
        return Ok(value);
    }
    let value = read()?;
    let _finding = hold().insert(key, value.clone());
    Ok(value)
}
