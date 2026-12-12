//! A source's check at the act that made it readable: one sync, as its timer would run it, so
//! the line says what it found before the person leaves the page.

use std::path::PathBuf;

use suzatary_health::health::SourceKey;
use suzatary_health::health::plugin::PluginName;

use crate::commands::plugin::{Bundles, Placed, effects, place, roots, sync};
use crate::instance::Instance;
use suzatary_google::google::Endpoints;

/// Syncs a source of the instance file at `instance`, read again for each check, so a link of
/// a plugin declared since the server started is checked too; Google is asked at `google`.
pub struct Synced {
    instance: PathBuf,
    google: Endpoints,
}

impl Synced {
    #[must_use]
    pub fn of(instance: &Instance, google: &Endpoints) -> Self {
        Self {
            instance: instance.path.clone(),
            google: google.clone(),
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
            SourceKey::GoogleCalendar(_) => {
                let (lines, _) = crate::commands::calendars::sync_calendars(
                    &instance,
                    suzatary_io_mail::google::Google::new(self.google.clone()),
                    &suzatary_io_local::source_health::beside(&instance.mail.heartbeat),
                );
                for line in lines {
                    tracing::info!("check: {line}");
                }
            }
            SourceKey::Mail(_) | SourceKey::Drive => {
                tracing::info!("check: {source} is read by its timer alone");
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
        let accounts = instance.mail.accounts.accounts();
        match place(manifest, accounts, (&host, &roots)) {
            Placed::Runs(loaded) => {
                let health = suzatary_io_local::source_health::beside(&instance.mail.heartbeat);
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
