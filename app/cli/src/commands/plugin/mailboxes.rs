//! The instance's mailbox plugins, as `suzatary sync` runs them: each table's bundle read at its
//! pin and loaded by one host, started on the first account a plugin reads.

use std::sync::OnceLock;

use suzatary_io_mail::plugged::Mailboxes;
use suzatary_plugin::{Budget, Effects, Host, MailSource};
use suzatary_services::plugin::{Manifest, Roots};

use super::bundled;
use crate::instance::Instance;

pub struct Deployed {
    manifests: Vec<Manifest>,
    roots: Roots,
    effects: Effects,
    host: OnceLock<Result<Host, String>>,
}

impl Deployed {
    #[must_use]
    pub fn of(instance: &Instance) -> Self {
        Self {
            manifests: instance.plugins.manifests.clone(),
            roots: super::roots(instance, &super::Bundles::default()),
            effects: super::effects(instance),
            host: OnceLock::new(),
        }
    }
}

impl Mailboxes for Deployed {
    fn load(&self, table: &str) -> Result<(MailSource, Effects), String> {
        let manifest = (self.manifests.iter())
            .find(|manifest| manifest.name().as_str() == table)
            .ok_or_else(|| format!("no [[plugins]] table is named {table:?}"))?;
        let host = (self.host)
            .get_or_init(|| Host::new(Budget::default()).map_err(|failed| failed.to_string()))
            .as_ref()
            .map_err(|failed| format!("the plugin host did not start: {failed}"))?;
        let files = bundled::Files::pinned(manifest, &self.roots)?;
        let source = host
            .load_mailbox(manifest.allowed().clone(), &files.component)
            .map_err(|refused| format!("plugin {table} was not loaded: {refused}"))?;
        Ok((source, self.effects.clone()))
    }
}
