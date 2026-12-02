//! A bundle's own manifest, `plugin.toml`: what the bundle is named and the files it holds.

use serde::Deserialize;

use super::{BundlePath, Manifest};
use suzatary_health::health::plugin::{ManifestError, PluginName};

/// `plugin.toml`, parsed: the plugin's name, its component and its schema, each a path under
/// the bundle's directory. It grants nothing: a deployment's `[[plugins]]` table does.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Raw")]
pub struct Bundle {
    name: PluginName,
    component: BundlePath,
    schema: BundlePath,
}

/// The file as its author spells it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    name: String,
    component: String,
    schema: String,
}

impl TryFrom<Raw> for Bundle {
    type Error = ManifestError;

    fn try_from(raw: Raw) -> Result<Self, Self::Error> {
        Ok(Self {
            name: PluginName::parse(&raw.name)?,
            component: BundlePath::parse(&raw.component, "wasm")
                .ok_or(ManifestError::BadComponent(raw.component))?,
            schema: BundlePath::parse(&raw.schema, "schema")
                .ok_or(ManifestError::BadSchema(raw.schema))?,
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

    /// This bundle under the grant of `origins` and `credentials`, through the door the instance
    /// file's tables go through.
    ///
    /// # Errors
    /// The [`ManifestError`] the instance file's table would be refused with.
    pub fn granted<'c>(
        &self,
        origins: &[String],
        credentials: impl IntoIterator<Item = &'c str>,
    ) -> Result<Manifest, ManifestError> {
        let origins: Vec<&str> = origins.iter().map(String::as_str).collect();
        credentials.into_iter().try_fold(
            Manifest::declare(
                self.name.as_str(),
                self.component.as_str(),
                self.schema.as_str(),
                &origins,
            )?,
            |manifest, credential| manifest.with_link(credential),
        )
    }
}
