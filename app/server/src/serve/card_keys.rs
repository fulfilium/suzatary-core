//! The one-time keys of the cards that take a value: one file per card in a box-local directory
//! that the vault does not back up, so deleting a key destroys every copy of it.

use std::path::PathBuf;
use std::sync::Mutex;

use suzatary_inbox::secretary::card_key::CardKey;
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::sealed_value::CardPublic;
use suzatary_io_local::docs::{DocCodec, Docs};
use suzatary_io_local::texts::SystemEntropy;
use suzatary_store::store::{Doc, Gets, StoreError};

pub struct CardKeys {
    docs: Docs<ProposalId, CardKey>,
    dir: PathBuf,
    /// Held while a key is drawn, so two first readers of a card are given one key.
    drawing: Mutex<()>,
}

/// The file is the key's bytes.
const CODEC: DocCodec<ProposalId, CardKey> = DocCodec {
    print: |_, key| Ok(key.bytes().to_vec()),
    parse: |_, bytes| Ok(CardKey::read(&bytes)),
};

impl CardKeys {
    /// The directory is made on the first key.
    #[must_use]
    pub fn open(dir: PathBuf) -> Self {
        let under = dir.clone();
        Self {
            docs: Docs::new(
                "card keys",
                move |card: &ProposalId| under.join(card.as_str()),
                &CODEC,
            )
            .private(),
            dir,
            drawing: Mutex::new(()),
        }
    }

    /// The public half of the card's key, which a first read draws and keeps.
    pub fn public(&self, card: &ProposalId) -> Result<CardPublic, StoreError> {
        let _drawing = self
            .drawing
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(key) = self.docs.get(card)? {
            return Ok(key.public());
        }
        let key = CardKey::draw(&SystemEntropy)
            .map_err(|why| StoreError::unwritable("card keys", why))?;
        self.docs.set(card, &key)?;
        Ok(key.public())
    }

    pub fn get(&self, card: &ProposalId) -> Result<Option<CardKey>, StoreError> {
        self.docs.get(card)
    }

    pub fn remove(&self, card: &ProposalId) -> Result<(), StoreError> {
        self.docs.remove(card)
    }

    /// The cards whose keys are kept.
    pub fn held(&self) -> Result<Vec<ProposalId>, StoreError> {
        let unreadable = |why: std::io::Error| StoreError::unreadable("card keys", why.to_string());
        let names = match std::fs::read_dir(&self.dir) {
            Ok(names) => names,
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(why) => return Err(unreadable(why)),
        };
        let mut held = Vec::new();
        for entry in names {
            let name = entry.map_err(unreadable)?.file_name();
            held.extend(name.to_str().and_then(|name| ProposalId::new(name).ok()));
        }
        Ok(held)
    }
}
