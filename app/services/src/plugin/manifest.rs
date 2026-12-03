//! A plugin as an instance declares it: its grant, and the bundle it runs, pinned by digest.

use serde::Deserialize;

use super::{Digest, Grant, Whence};
use suzatary_health::health::SourceKey;
use suzatary_health::health::plugin::{CredentialName, ManifestError, Origin, PluginName};

/// One `[[plugins]]` table, parsed: the grant, and where its bundle comes from with the digest of
/// each file the box loads of it.
///
/// Deserialising is the one way to build one from text, through `Raw`'s `TryFrom`, so a value of
/// this type cannot hold an origin or a credential the file did not declare.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Raw")]
pub struct Manifest {
    grant: Grant,
    pin: Pin,
}

/// The bundle a manifest runs: bytes with another digest are never loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub from: Whence,
    pub component: Digest,
    pub schema: Digest,
}

/// The table as the file spells it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    name: String,
    from: String,
    component: String,
    schema: String,
    #[serde(default)]
    origins: Vec<String>,
    #[serde(default)]
    credentials: Vec<String>,
}

impl TryFrom<Raw> for Manifest {
    type Error = ManifestError;

    fn try_from(raw: Raw) -> Result<Self, Self::Error> {
        let origins: Vec<&str> = raw.origins.iter().map(String::as_str).collect();
        let grant = raw
            .credentials
            .iter()
            .try_fold(Grant::new(&raw.name, &origins)?, |grant, credential| {
                grant.with_link(credential)
            })?;
        let pin = Pin {
            from: Whence::parse(&raw.from)?,
            component: Digest::parse(&raw.component)?,
            schema: Digest::parse(&raw.schema)?,
        };
        Ok(Self { grant, pin })
    }
}

/// Test support: a pin of no bundle's files, which only a run that never loads it can hold.
#[cfg(any(test, feature = "nothing"))]
impl Pin {
    #[must_use]
    pub fn of_nothing(from: Whence) -> Self {
        Self {
            from,
            component: Digest::of(b""),
            schema: Digest::of(b""),
        }
    }
}

/// Test support: plugin `name` from the release's bundle of its name, pinned to nothing, with
/// `credentials`.
#[cfg(any(test, feature = "nothing"))]
impl Manifest {
    #[must_use]
    pub fn of_nothing(name: &str, credentials: &[&str]) -> Self {
        let bundle = PluginName::parse(name).expect("a plugin name");
        let pin = Pin::of_nothing(Whence::Release(bundle));
        let declared = Self::declare(name, pin, &[]).expect("a manifest");
        credentials.iter().fold(declared, |manifest, credential| {
            manifest.with_link(credential).expect("a credential")
        })
    }
}

impl Manifest {
    /// The manifest of `pin` with no credential, through the checks the file's tables go
    /// through: what a template declares when the instance has none of its plugin.
    ///
    /// # Errors
    /// The [`ManifestError`] the file's table would be refused with.
    pub fn declare(name: &str, pin: Pin, origins: &[&str]) -> Result<Self, ManifestError> {
        Ok(Self {
            grant: Grant::new(name, origins)?,
            pin,
        })
    }

    /// What it may reach, which the host checks each request against.
    #[must_use]
    pub fn grant(&self) -> &Grant {
        &self.grant
    }

    /// The bundle it runs.
    #[must_use]
    pub fn pin(&self) -> &Pin {
        &self.pin
    }

    /// This manifest with one more credential, refused as the file would refuse it.
    ///
    /// # Errors
    /// A name outside its namespace, or one it already declares.
    pub fn with_link(&self, name: &str) -> Result<Self, ManifestError> {
        Ok(Self {
            grant: self.grant.with_link(name)?,
            pin: self.pin.clone(),
        })
    }

    /// This manifest without the credential `name`.
    #[must_use]
    pub fn without_credential(&self, name: &str) -> Self {
        Self {
            grant: self.grant.without_credential(name),
            pin: self.pin.clone(),
        }
    }

    /// This manifest allowed `origin` too.
    #[must_use]
    pub fn with_origin(&self, origin: Origin) -> Self {
        Self {
            grant: self.grant.with_origin(origin),
            pin: self.pin.clone(),
        }
    }

    #[must_use]
    pub fn name(&self) -> &PluginName {
        self.grant.name()
    }

    #[must_use]
    pub fn allows(&self, origin: &Origin) -> bool {
        self.grant.allows(origin)
    }

    pub fn origins(&self) -> impl Iterator<Item = &Origin> {
        self.grant.origins()
    }

    #[must_use]
    pub fn declared(&self, name: &str) -> Option<&CredentialName> {
        self.grant.declared(name)
    }

    pub fn credentials(&self) -> impl Iterator<Item = &CredentialName> {
        self.grant.credentials()
    }

    #[must_use]
    pub fn ran(&self) -> SourceKey {
        self.grant.ran()
    }

    #[must_use]
    pub fn link(&self, credential: &CredentialName) -> SourceKey {
        self.grant.link(credential)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Deserialize)]
    struct Instance {
        plugins: Vec<Manifest>,
    }

    fn parse(toml: &str) -> Result<Manifest, String> {
        toml::from_str::<Instance>(toml)
            .map(|mut instance| instance.plugins.remove(0))
            .map_err(|failed| failed.message().to_owned())
    }

    const CALENDAR: &str = r#"
        [[plugins]]
        name = "calendar"
        from = "data:plugins/ics"
        component = "sha256:0000000000000000000000000000000000000000000000000000000000000000"
        schema = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
        origins = ["https://calendar.google.com", "https://api.example.com"]
        credentials = ["PLUGIN_CALENDAR_HOME", "PLUGIN_CALENDAR_WORK"]
    "#;

    /// The grant is the security boundary of the manifest: each way the file could reach past
    /// its own origins and its own namespace is refused when the file is read.
    #[test]
    fn every_overreach_is_refused_when_the_file_is_read() {
        let manifest = parse(CALENDAR).expect("the calendar manifest");
        assert!(manifest.allows(&Origin::parse("https://api.example.com").expect("an origin")));
        assert!(!manifest.allows(&Origin::parse("https://example.com").expect("an origin")));
        assert!(manifest.declared("PLUGIN_CALENDAR_WORK").is_some());
        assert_eq!(manifest.declared("MODEL_TOKEN"), None);
        for (from, to, said) in [
            (
                "PLUGIN_CALENDAR_HOME",
                "MODEL_TOKEN",
                "must start with PLUGIN_CALENDAR_",
            ),
            (
                "PLUGIN_CALENDAR_WORK",
                "PLUGIN_CALENDAR_HOME",
                "declared twice",
            ),
            (
                "data:plugins/ics",
                "data:../ics",
                "not where a bundle comes from",
            ),
            ("sha256:0000", "sha1:0000", "not a digest"),
            (
                "https://api.example.com\"",
                "https://calendar.google.com:443\"",
                "allowed twice",
            ),
            (
                "https://api.example.com\"",
                "https://api.example.com/feed\"",
                "not an origin",
            ),
            (
                "name = \"calendar\"",
                "name = \"calendar\"\nsockets = true",
                "unknown field",
            ),
            (
                "name = \"calendar\"",
                "name = \"calendar\"\nworld = \"source@0.3.0\"",
                "unknown field",
            ),
        ] {
            let toml = CALENDAR.replacen(from, to, 1);
            assert_ne!(toml, CALENDAR, "{from:?} is not in the fixture");
            let refused = parse(&toml).expect_err(&format!("{from:?} -> {to:?}"));
            assert!(refused.contains(said), "{refused}");
        }
    }
}
