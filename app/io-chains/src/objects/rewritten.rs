//! A store's objects rewritten in place, under the store's hold.

use super::{Objects, Prodrome as _, Store, StoreError};
use prodrome_store::rewrite::{self, Moved, Plan, Signers};

impl<E: Store> Objects<E> {
    /// The objects `plan` names left out or written again through `map`, under the store's
    /// hold ([`prodrome_store::rewrite::rewrite`]); what happened to each object, by its old name.
    ///
    /// # Errors
    /// [`StoreError::NotAppended`]: nothing was written.
    pub fn rewritten(
        &self,
        plan: &Plan,
        map: impl Fn(&E) -> E,
        sign: &Signers,
    ) -> Result<Moved, StoreError> {
        let _held = self.locked()?;
        let watching = self.watching()?;
        let moved = rewrite::rewrite(&self.events, plan, map, sign);
        watching.wrote();
        moved.map_err(|e| Self::not_appended(e))
    }
}
