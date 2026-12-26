//! The source register every reader holds: the kept one, restricted to what is declared now.

use crate::instance::{Instance, InstanceEdits};
use prodrome_data::sign::PublicKey;
use suzatary_connect::settings::Configuration as _;
use suzatary_health::health::{Healths, Register, SourceKey};
use suzatary_io_chains::objects::Objects;
use suzatary_io_local::source_health::Health;
use suzatary_record::record::ChainEvent;
use suzatary_signatures::signatures;
use suzatary_store::store::StoreError;

/// Writers keep the whole register; a reader gets this, so it cannot speak of a source that is
/// gone.
pub(crate) struct DeclaredHealth {
    kept: Health,
    configuration: InstanceEdits,
    chains: Vec<Objects<ChainEvent>>,
    root: PublicKey,
}

impl DeclaredHealth {
    #[must_use]
    pub(crate) fn of(instance: &Instance) -> Self {
        Self {
            kept: instance.source_health(),
            configuration: InstanceEdits::of(instance),
            chains: instance
                .chains
                .iter()
                .map(|chain| {
                    crate::commands::opened(chain, crate::commands::door::Opened::ByTheBox)
                })
                .collect(),
            root: instance.root().clone(),
        }
    }

    /// Whether any chain trusts `device`'s key.
    fn signs(&self, device: &PublicKey) -> Result<bool, StoreError> {
        for chain in &self.chains {
            if !signatures::trusted_for(chain, &self.root, device)?.is_empty() {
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
            | SourceKey::Drive => declared.contains(source),
        }))
    }
}
