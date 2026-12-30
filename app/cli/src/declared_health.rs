//! The source register every reader holds: the kept one, restricted to what is declared now.

use crate::instance::{Instance, InstanceEdits};
use crate::wiring::Stores;
use prodrome_data::sign::PublicKey;
use std::sync::Arc;
use suzatary_connect::settings::Configuration as _;
use suzatary_health::health::{Healths, Register, SourceKey};
use suzatary_io_chains::objects::Objects;
use suzatary_io_local::source_health::Health;
use suzatary_record::record::ChainEvent;
use suzatary_signatures::signatures;
use suzatary_store::store::{Signing, StoreError};

/// Writers keep the whole register; a reader gets this, so it cannot speak of a source that is
/// gone.
pub(crate) struct DeclaredHealth {
    kept: Health,
    configuration: InstanceEdits,
    chains: Vec<Arc<Signing<Objects<ChainEvent>>>>,
    root: PublicKey,
}

impl DeclaredHealth {
    /// Over the process's own open `chains`, so that each remembers one graph.
    #[must_use]
    pub(crate) fn of<'a>(instance: &Instance, chains: impl Iterator<Item = &'a Stores>) -> Self {
        Self {
            kept: instance.source_health(),
            configuration: InstanceEdits::of(instance),
            chains: chains.map(|stores| Arc::clone(&stores.chain)).collect(),
            root: instance.root().clone(),
        }
    }

    /// Whether any chain trusts `device`'s key.
    fn signs(&self, device: &PublicKey) -> Result<bool, StoreError> {
        for chain in &self.chains {
            if !signatures::trusted_for(&**chain, &self.root, device)?.is_empty() {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

impl Register<SourceKey> for DeclaredHealth {
    fn healths(&self) -> Result<Healths<SourceKey>, StoreError> {
        let kept = self.kept.healths()?;
        let declared = self
            .configuration
            .declared()
            .map_err(|failed| StoreError::unreadable("instance file", failed))?
            .sources();
        let mut revoked = Vec::new();
        for (source, _) in kept.readings() {
            if let SourceKey::Device(device) = source
                && !self.signs(device)?
            {
                revoked.push(source.clone());
            }
        }
        Ok(kept.only(|source| match source {
            SourceKey::Device(_) => !revoked.contains(source),
            SourceKey::Search => true,
            SourceKey::Mail(_)
            | SourceKey::Plugin(_)
            | SourceKey::Link { .. }
            | SourceKey::Delivery(_)
            | SourceKey::Drive => declared.contains(source),
        }))
    }
}
