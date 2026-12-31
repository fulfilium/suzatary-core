//! A source's check at the act that made it readable: one sync, as its timer would run it, so
//! the line says what it found before the person leaves the page.

use std::path::PathBuf;

use suzatary_health::health::SourceKey;
use suzatary_health::health::plugin::PluginName;

use crate::commands::plugin::{Bundles, Placed, effects, place, roots, sync};
use crate::instance::Instance;

/// Syncs a source of the instance file at `instance`, read again for each check, so a link of
/// a plugin declared since the server started is checked too.
pub struct Synced {
    instance: PathBuf,
}

impl Synced {
    #[must_use]
    pub fn of(instance: &Instance) -> Self {
        Self {
            instance: instance.path.clone(),
        }
    }
}

impl suzatary_connect::settings::Checks for Synced {
    fn check(&self, source: &SourceKey) {
        let instance = match Instance::open(&self.instance) {
            Ok(instance) => instance,
            Err(failed) => {
                tracing::warn!("check: {source} was not read: the instance file: {failed:#}");
                return;
            }
        };
        match source {
            SourceKey::Plugin(plugin) | SourceKey::Link { plugin, .. } => {
                Self::plugin(&instance, plugin);
            }
            SourceKey::Delivery(_)
            | SourceKey::Mail(_)
            | SourceKey::Drive
            | SourceKey::Search
            | SourceKey::Device(_) => {
                tracing::info!("check: {source} is not read on request");
            }
        }
    }
}

impl Synced {
    fn plugin(instance: &Instance, plugin: &PluginName) {
        let Some(manifest) = instance.plugins.named(plugin.as_str()) else {
            tracing::warn!("check: {plugin} is not declared in the instance file");
            return;
        };
        let host = match suzatary_plugin::Host::new(suzatary_plugin::Budget::default()) {
            Ok(host) => host,
            Err(failed) => {
                tracing::warn!("check: {plugin} was not synced: the plugin host: {failed}");
                return;
            }
        };
        let roots = roots(instance, &Bundles::default());
        let accounts = &instance.mail.accounts;
        match place(manifest, accounts, (&host, &roots)) {
            Placed::Runs(loaded) => {
                let health = instance.source_health();
                let report = sync(
                    loaded,
                    manifest,
                    &instance.plugins,
                    &effects(instance),
                    &health,
                );
                tracing::info!("check: {}", report.line);
            }
            Placed::Elsewhere(role) => {
                tracing::info!("check: {plugin} is {}", role.runner());
            }
        }
    }
}
