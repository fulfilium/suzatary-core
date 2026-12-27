//! The last word each device's phone app said, by the device's key. It lives beside the triage
//! heartbeat, box-local and never pushed; a later report replaces a word, and a revocation
//! drops it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;
use suzatary_store::store::StoreError;

use crate::docs::{DocCodec, Docs, Locked};

/// The file's name, beside the heartbeat.
pub const FILE: &str = "phone-words.json";

#[must_use]
pub fn file_beside(heartbeat: &Path) -> PathBuf {
    heartbeat.with_file_name(FILE)
}

#[derive(Debug, Clone)]
pub struct PhoneWords<W: 'static> {
    held: Locked<BTreeMap<String, W>>,
}

impl<W: Clone + Serialize + DeserializeOwned + Sync + 'static> PhoneWords<W> {
    /// The words beside `heartbeat`, their lock beside them.
    #[must_use]
    pub fn beside(heartbeat: &Path) -> Self {
        let path = file_beside(heartbeat);
        let lock = path.with_extension("lock");
        let docs = Docs::new("phone words", move |()| path.clone(), &DocCodec::JSON).private();
        Self {
            held: Locked::new(docs, lock),
        }
    }

    pub fn all(&self) -> Result<BTreeMap<String, W>, StoreError> {
        Ok(self.held.get()?.unwrap_or_default())
    }

    /// `word` is what the device `key` said last.
    pub fn hear(&self, key: &str, word: W) -> Result<(), StoreError> {
        self.held.rewrite(|held| {
            let mut words = held.cloned().unwrap_or_default();
            words.insert(key.to_owned(), word);
            Some(words)
        })?;
        Ok(())
    }

    pub fn forget(&self, key: &str) -> Result<(), StoreError> {
        self.held.rewrite(|held| {
            let mut words = held?.clone();
            words.remove(key)?;
            Some(words)
        })?;
        Ok(())
    }
}
