use prodrome_data::event::Hash;
use prodrome_data::schema::Schema;
use prodrome_memo::{Key, Namer, name};

use super::{Prodrome, StoreError};

/// What a reading reads: stores at their heads, and an argument no store holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Version {
    stores: Vec<Hash>,
    argument: Vec<u8>,
}

impl Version {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// With `store` at its heads now, read before the reading itself.
    ///
    /// # Errors
    /// [`StoreError`] when the heads do not read.
    pub fn store<E: Schema, S: Prodrome<E> + ?Sized>(
        mut self,
        label: &str,
        store: &S,
    ) -> Result<Self, StoreError> {
        let mut heads = store.tips()?;
        heads.sort();
        self.stores.push(name(label.as_bytes(), &heads));
        Ok(self)
    }

    #[must_use]
    pub fn given(mut self, argument: &[u8]) -> Self {
        self.argument = argument.to_vec();
        self
    }

    /// The key of `function`'s reading at this version. Not for words kept apart from the heads:
    /// an erased key leaves the heads where they stood.
    #[must_use]
    pub fn key(&self, function: &[u8]) -> Key {
        let mut argument = Namer::new(&self.argument);
        for store in &self.stores {
            argument.child(store);
        }
        Key {
            function: name(function, []),
            argument: argument.finish(),
        }
    }
}
