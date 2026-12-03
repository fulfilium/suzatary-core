//! A bundle's own manifest, `plugin.toml`: what the bundle is named and the files it holds.

use serde::Deserialize;

use super::{Allowed, BundlePath, Setup};
use suzatary_health::health::plugin::{ManifestError, PluginName};

/// `plugin.toml`, parsed: the plugin's name, its component and its schema, each a path under
/// the bundle's directory, and the setup Settings offers it by, if it declares one. It grants
/// nothing: a deployment's `[[plugins]]` table does.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Raw")]
pub struct Bundle {
    name: PluginName,
    component: BundlePath,
    schema: BundlePath,
    setup: Option<Setup>,
}

/// The file as its author spells it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    name: String,
    component: String,
    schema: String,
    setup: Option<toml::Table>,
}

impl TryFrom<Raw> for Bundle {
    type Error = ManifestError;

    fn try_from(raw: Raw) -> Result<Self, Self::Error> {
        let name = PluginName::parse(&raw.name)?;
        Ok(Self {
            component: BundlePath::parse(&raw.component, "wasm")
                .ok_or(ManifestError::BadComponent(raw.component))?,
            schema: BundlePath::parse(&raw.schema, "schema")
                .ok_or(ManifestError::BadSchema(raw.schema))?,
            setup: raw
                .setup
                .map(|table| Setup::parse(&name, table))
                .transpose()?,
            name,
        })
    }
}

impl Bundle {
    #[must_use]
    pub fn name(&self) -> &PluginName {
        &self.name
    }

    #[must_use]
    pub fn component(&self) -> &BundlePath {
        &self.component
    }

    #[must_use]
    pub fn schema(&self) -> &BundlePath {
        &self.schema
    }

    #[must_use]
    pub fn setup(&self) -> Option<&Setup> {
        self.setup.as_ref()
    }

    /// This bundle's plugin given `origins` and `credentials`, through the checks the instance
    /// file's tables go through.
    ///
    /// # Errors
    /// The [`ManifestError`] the instance file's table would be refused with.
    pub fn allowed<'c>(
        &self,
        origins: &[String],
        credentials: impl IntoIterator<Item = &'c str>,
    ) -> Result<Allowed, ManifestError> {
        let origins: Vec<&str> = origins.iter().map(String::as_str).collect();
        credentials.into_iter().try_fold(
            Allowed::new(self.name.as_str(), &origins)?,
            |allowed, credential| allowed.with_link(credential),
        )
    }
}
