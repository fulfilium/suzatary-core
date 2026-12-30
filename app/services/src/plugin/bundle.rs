//! A bundle's own manifest, `plugin.toml`: what the bundle is named and the files it holds.

use serde::Deserialize;

use super::{BundlePath, Does, Setup};
use suzatary_health::health::plugin::{ManifestError, PluginName};

/// `plugin.toml`, parsed: the plugin's name, its component and its schema, each a path under the
/// bundle's directory, what it does for the person, and the setup Settings offers it by, each if it
/// says so. It grants nothing: a deployment's `[[plugins]]` table does.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Raw")]
pub struct Bundle {
    name: PluginName,
    component: BundlePath,
    schema: BundlePath,
    does: Option<Does>,
    setup: Option<Setup>,
}

/// The file as its author spells it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    name: String,
    component: String,
    schema: String,
    does: Option<String>,
    setup: Option<toml::Table>,
}

impl TryFrom<Raw> for Bundle {
    type Error = ManifestError;

    fn try_from(raw: Raw) -> Result<Self, Self::Error> {
        let name = PluginName::parse(&raw.name)?;
        let component = BundlePath::parse(&raw.component, "wasm")
            .ok_or(ManifestError::BadComponent(raw.component))?;
        let schema =
            BundlePath::parse(&raw.schema, "schema").ok_or(ManifestError::BadSchema(raw.schema))?;
        Ok(Self {
            component,
            schema,
            does: raw.does.as_deref().map(Does::parse).transpose()?,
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
    pub fn does(&self) -> Option<&Does> {
        self.does.as_ref()
    }

    #[must_use]
    pub fn setup(&self) -> Option<&Setup> {
        self.setup.as_ref()
    }
}
