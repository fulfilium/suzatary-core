//! The instance's hosted plugins, as the box runs them: each table's bundle read at its pin and
//! loaded by one host, started on the first plugin loaded. `suzatary sync` loads the mailboxes
//! and a push loads the sinks.

use std::sync::OnceLock;

use prodrome_data::instant::instant_of;
use suzatary_base::capability::Clock as _;
use suzatary_base::capability::Secret;
use suzatary_health::health::plugin::PluginName;
use suzatary_io_access::secrets::SecretError;
use suzatary_io_local::clock::SystemClock;
use suzatary_io_local::source_health::Health;
use suzatary_io_mail::plugged::Mailboxes;
use suzatary_io_sources::notify::Sinks;
use suzatary_plugin::{Budget, Effects, Host, Hosted, LoadError, Lookup, MailSource, Sink};
use suzatary_services::plugin::{Allowed, Manifest, NTFY, NTFY_TOPIC, Pin, Roots, delivered};

use super::bundled;
use crate::instance::Instance;

pub struct Deployed {
    manifests: Vec<Manifest>,
    roots: Roots,
    effects: Effects,
    health: Health,
    host: OnceLock<Result<Host, String>>,
}

impl Deployed {
    #[must_use]
    pub fn of(instance: &Instance) -> Self {
        Self::new(
            instance.plugins.manifests.clone(),
            super::roots(instance, &super::Bundles::default()),
            super::effects(instance),
            suzatary_io_local::source_health::beside(&instance.mail.heartbeat),
        )
    }

    /// The tables `manifests`, their bundles read in `roots`, each run reaching what `effects` do.
    #[must_use]
    pub fn new(manifests: Vec<Manifest>, roots: Roots, effects: Effects, health: Health) -> Self {
        Self {
            manifests,
            roots,
            effects,
            health,
            host: OnceLock::new(),
        }
    }

    /// The table `table`'s bundle, loaded by `load` on the one host, with what its run reaches.
    fn hosted<T>(
        &self,
        table: &str,
        load: impl FnOnce(&Host, Allowed, &bundled::Files) -> Result<T, LoadError>,
    ) -> Result<(T, Effects), String> {
        let manifest = (self.manifests.iter())
            .find(|manifest| manifest.name().as_str() == table)
            .ok_or_else(|| format!("no [[plugins]] table is named {table:?}"))?;
        let host = (self.host)
            .get_or_init(|| Host::new(Budget::default()).map_err(|failed| failed.to_string()))
            .as_ref()
            .map_err(|failed| format!("the plugin host did not start: {failed}"))?;
        let files = bundled::Files::pinned(manifest, &self.roots)?;
        let loaded = load(host, manifest.allowed().clone(), &files)
            .map_err(|refused| format!("plugin {table} was not loaded: {refused}"))?;
        Ok((loaded, self.effects.clone()))
    }
}

impl Deployed {
    /// The first declared lookup, loaded; `None` when no table pins one.
    pub fn lookup(&self) -> Option<Result<(Lookup, Effects), String>> {
        let declared = (self.manifests.iter())
            .find(|manifest| matches!(manifest.pin(), Pin::Lookup { .. }))?;
        let table = declared.name().as_str();
        let (hosted, effects) = match self.hosted(table, |host, allowed, files| {
            host.load_hosted(allowed, files.loadable())
        }) {
            Ok(loaded) => loaded,
            Err(refused) => return Some(Err(refused)),
        };
        Some(match hosted {
            Hosted::Lookup(lookup) => Ok((lookup, effects)),
            Hosted::Source(_) | Hosted::Mailbox(_) | Hosted::Sink(_) => {
                Err(format!("plugin {table} is not a lookup"))
            }
        })
    }
}

impl Mailboxes for Deployed {
    fn load(&self, table: &str) -> Result<(MailSource, Effects), String> {
        self.hosted(table, |host, allowed, files| {
            host.load_mailbox(allowed, files.component())
        })
    }
}

impl Sinks for Deployed {
    fn grant(&self, plugin: &str, reason: &str) -> Result<Option<Secret>, SecretError> {
        let named = (self.manifests.iter())
            .find(|manifest| manifest.name().as_str() == plugin)
            .and_then(|manifest| manifest.allowed().grants().next());
        match named {
            Some(grant) => self.effects.secrets.get(grant.name().as_str(), reason),
            None => Ok(None),
        }
    }

    fn topic(&self, reason: &str) -> Result<Option<Secret>, SecretError> {
        let declared = (self.manifests.iter()).any(|manifest| manifest.name().as_str() == NTFY);
        if declared {
            self.effects.secrets.get(NTFY_TOPIC, reason)
        } else {
            Ok(None)
        }
    }

    fn delivered(&self, plugin: &PluginName, came: Result<(), &str>) {
        let delivery = delivered(plugin, instant_of(SystemClock.now()), came);
        if let Err(err) = self.health.join(&delivery) {
            eprintln!("plugin {plugin}: its delivery was not recorded: {err}");
        }
    }

    fn load(&self, plugin: &str) -> Result<(Sink, Effects), String> {
        let (hosted, effects) = self.hosted(plugin, |host, allowed, files| {
            host.load_hosted(allowed, files.loadable())
        })?;
        match hosted {
            Hosted::Sink(sink) => Ok((sink, effects)),
            Hosted::Source(_) | Hosted::Mailbox(_) | Hosted::Lookup(_) => {
                Err(format!("plugin {plugin} is not a sink"))
            }
        }
    }
}
