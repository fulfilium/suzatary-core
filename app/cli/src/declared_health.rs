//! The source register every reader holds: the kept one, restricted to what is declared now.

use crate::instance::{Instance, InstanceEdits};
use crate::wiring::Stores;
use prodrome_data::sign::PublicKey;
use std::collections::BTreeSet;
use std::sync::Arc;
use suzatary_connect::connect::Declared;
use suzatary_connect::settings::Configuration as _;
use suzatary_health::health::{Healths, Register, SourceKey};
use suzatary_io_chains::objects::Objects;
use suzatary_io_local::source_health::Health;
use suzatary_record::record::ChainEvent;
use suzatary_signatures::signatures;
use suzatary_store::store::{Reads as _, Signing, StoreError};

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
    pub(crate) fn of<'a>(
        instance: &Instance,
        configuration: InstanceEdits,
        chains: impl Iterator<Item = &'a Stores>,
    ) -> Self {
        Self {
            kept: instance.source_health(),
            configuration,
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

    /// # Errors
    /// A chain that cannot be read, or that holds no object: it can not say whom it trusts.
    fn begun(&self) -> Result<(), StoreError> {
        for chain in &self.chains {
            if chain.objects()?.is_empty() {
                return Err(StoreError::unreadable("chain", "it holds nothing"));
            }
        }
        Ok(())
    }

    /// `register` without the sources that `of_tables` does not name in the instance file as it
    /// reads now, and without the devices no chain trusts.
    fn standing(
        &self,
        register: Healths<SourceKey>,
        of_tables: impl Fn(&Declared) -> BTreeSet<SourceKey>,
    ) -> Result<Healths<SourceKey>, StoreError> {
        let declared = self
            .configuration
            .declared()
            .map_err(|failed| StoreError::unreadable("instance file", failed))?;
        let tables = of_tables(&declared);
        let mut revoked = Vec::new();
        for (source, _) in register.readings() {
            if let SourceKey::Device(device) = source
                && !self.signs(device)?
            {
                revoked.push(source.clone());
            }
        }
        Ok(register.only(|source| match source {
            SourceKey::Device(_) => !revoked.contains(source),
            SourceKey::Search => true,
            SourceKey::Mail(_)
            | SourceKey::Plugin(_)
            | SourceKey::Link { .. }
            | SourceKey::Delivery(_)
            | SourceKey::Drive => tables.contains(source),
        }))
    }

    /// Removes from the kept register each entry of what is gone; answers how many. The tables and
    /// the chains are read under the register's lock, so an entry written for a connection added
    /// meanwhile is kept. Where either cannot be read, or a chain holds nothing, as in the middle
    /// of a restore, nothing is removed.
    pub(crate) fn clean(&self) -> Result<usize, StoreError> {
        let mut removed = Ok(0);
        self.kept.rewrite(|held| {
            let held = held?;
            let standing =
                (self.begun()).and_then(|()| self.standing(held.clone(), Declared::held));
            match standing {
                Ok(standing) => {
                    let gone = held.readings().count() - standing.readings().count();
                    removed = Ok(gone);
                    (gone > 0).then_some(standing)
                }
                Err(failed) => {
                    removed = Err(failed);
                    None
                }
            }
        })?;
        removed
    }
}

impl Register<SourceKey> for DeclaredHealth {
    fn healths(&self) -> Result<Healths<SourceKey>, StoreError> {
        self.standing(self.kept.healths()?, Declared::sources)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::plugin::Bundles;
    use crate::commands::plugin::bundled::{Files, MANIFEST, a_component};
    use crate::instance::tests::{GOOD, GOOD_ROOT};
    use crate::paths::Env;
    use std::path::Path;
    use suzatary_base::capability::Secret;
    use suzatary_health::health::plugin::PluginName;
    use suzatary_health::health::{Failure, Outcome};
    use suzatary_services::plugin::Whence;
    use suzatary_signatures::signatures::{BoxKeys, Signers};

    const ROOT_SEED: &str = "e2e0000000000000000000000000000000000000000000000000000000000b0c";
    const AGENT_SEED: &str = "e2e0000000000000000000000000000000000000000000000000000000000a9e";

    fn public(seed: &str) -> PublicKey {
        prodrome_dag::sign::Secret::new(seed)
            .expect("a seed")
            .public()
    }

    /// A `[[plugins]]` table pinned to a sink's bundle, which is written under `data`.
    fn a_sink(data: &Path, name: &str) -> String {
        let dir = data.join("plugins").join(name);
        std::fs::create_dir_all(&dir).expect("a bundle directory");
        std::fs::write(
            dir.join(MANIFEST),
            format!("name = \"{name}\"\ncomponent = \"it.wasm\"\nschema = \"it.schema\"\n"),
        )
        .expect("a manifest");
        std::fs::write(dir.join("it.wasm"), a_component("render")).expect("a component");
        std::fs::write(dir.join("it.schema"), "schema").expect("a schema");
        let from = format!("data:plugins/{name}");
        let pin =
            (Files::read(&dir).expect("the bundle")).pin(Whence::parse(&from).expect("a pin"));
        format!(
            "\n[[plugins]]\nname = \"{name}\"\nfrom = \"{from}\"\ncomponent = \"{}\"\n\
             schema = \"{}\"\norigins = [\"https://{name}.example.test\"]\n",
            pin.component, pin.schema
        )
    }

    /// A box whose file declares the sinks `pager` and `lost`, where the bundle of `lost` can not
    /// be opened, and whose one chain trusts the box's own key.
    fn a_box(data: &Path) -> (Instance, Vec<Stores>) {
        let mut text = GOOD
            .replace("/tmp/suzatary-test", &data.display().to_string())
            .replace(GOOD_ROOT, public(ROOT_SEED).as_str());
        text.push_str(&a_sink(data, "pager"));
        text.push_str(&a_sink(data, "lost"));
        std::fs::write(data.join("plugins/lost/it.wasm"), "other bytes").expect("a component");
        let path = data.join("instance.toml");
        std::fs::write(&path, text).expect("an instance file");
        let env = Env::under(data.join("home"), data.join("run"));
        let instance = Instance::read(&path, &env).expect("the instance reads");
        let keys = BoxKeys::of(
            &public(ROOT_SEED),
            &Secret::new(ROOT_SEED),
            &Secret::new(AGENT_SEED),
        )
        .expect("the keys");
        let signers = Signers::Held(keys);
        for chain in instance.chains.iter() {
            crate::commands::init::begin_chain(&chain.events).expect("a chain begins");
        }
        instance.adopt(&signers).whole().expect("the chain adopts");
        let chains = (instance.chains.iter())
            .map(|chain| Stores::of(chain, &signers))
            .collect();
        (instance, chains)
    }

    /// The clean-up keeps what is declared or trusted, in the use it has now, and all of a table
    /// whose bundle is not in hand; a second one changes nothing, and no reader sees a difference.
    #[test]
    fn a_clean_up_removes_what_is_gone_and_nothing_a_reader_shows() {
        let scratch = suzatary_testkit::scratch("declared-health");
        let (instance, chains) = a_box(scratch.path());
        let named = PluginName::known;
        let kept = [
            SourceKey::Delivery(named("pager")),
            SourceKey::Delivery(named("lost")),
            SourceKey::Plugin(named("lost")),
            SourceKey::Search,
            SourceKey::Device(public(ROOT_SEED)),
        ];
        let gone = [
            SourceKey::Plugin(named("pager")),
            SourceKey::Plugin(named("removed")),
            SourceKey::Delivery(named("removed")),
            SourceKey::Drive,
            SourceKey::Device(public(&"11".repeat(32))),
        ];
        let at = chrono::NaiveDate::from_ymd_opt(2026, 9, 14)
            .and_then(|day| day.and_hms_opt(9, 0, 0))
            .expect("an instant");
        let register = instance.source_health();
        for source in kept.iter().chain(&gone) {
            let failed = Outcome::Failed(Failure::Unclassified);
            register
                .join(&Healths::one(source.clone(), at, failed, "refused"))
                .expect("a try is recorded");
        }
        let configuration = InstanceEdits::reading(&instance, &Bundles::default());
        let health = DeclaredHealth::of(&instance, configuration, chains.iter());
        let shown = health.healths().expect("the reading");

        let removed = health.clean().expect("a clean-up");
        let left = register.healths().expect("the register");
        assert_eq!(
            left.readings()
                .map(|(source, _)| source.clone())
                .collect::<BTreeSet<_>>(),
            kept.into_iter().collect::<BTreeSet<_>>()
        );
        assert_eq!(removed, gone.len());
        assert_eq!(health.healths().expect("the reading"), shown);
        assert_eq!(health.clean().expect("a second clean-up"), 0);

        let chain = &instance.chains.first().events;
        let aside = scratch.path().join("chain-aside");
        std::fs::rename(chain, &aside).expect("the chain is moved away");
        health.clean().expect_err("the chain holds nothing");
        assert_eq!(register.healths().expect("the register"), left);
        std::fs::rename(&aside, chain).expect("the chain is moved back");

        std::fs::write(&instance.path, "not an instance").expect("the file is replaced");
        health.clean().expect_err("no table can be read");
        assert_eq!(register.healths().expect("the register"), left);
    }
}
