//! A plugin as an instance declares it: what it is allowed, and the bundle it runs, pinned by
//! digest.

use serde::Deserialize;

use super::{Allowed, Digest, Places, Whence};
use suzatary_health::health::SourceKey;
use suzatary_health::health::plugin::{CredentialName, ManifestError, Origin, PluginName};

/// One `[[plugins]]` table, parsed: what the plugin is allowed, and where its bundle comes from
/// with the digest of each file the box loads of it.
///
/// Deserialising is the one way to build one from text, through `Raw`'s `TryFrom`, so a value of
/// this type cannot hold a place, a credential or a grant the file did not declare.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Raw")]
pub struct Manifest {
    allowed: Allowed,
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
    servers: Vec<String>,
    #[serde(default)]
    credentials: Vec<String>,
    #[serde(default)]
    grants: Vec<RawGrant>,
}

/// One `[[plugins.grants]]` table as the file spells it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawGrant {
    name: String,
    flow: String,
    purpose: Vec<String>,
    server: Option<String>,
    origin: Option<String>,
    #[serde(default)]
    paths: Vec<String>,
}

impl TryFrom<Raw> for Manifest {
    type Error = ManifestError;

    fn try_from(raw: Raw) -> Result<Self, Self::Error> {
        let origins: Vec<&str> = raw.origins.iter().map(String::as_str).collect();
        let allowed = Allowed::new(&raw.name, &origins)?;
        let allowed = raw
            .servers
            .iter()
            .try_fold(allowed, |allowed, server| allowed.with_server(server))?;
        let allowed = raw
            .credentials
            .iter()
            .try_fold(allowed, |allowed, credential| allowed.with_link(credential))?;
        let allowed = raw.grants.iter().try_fold(allowed, |allowed, grant| {
            let places = Places::parse(
                &grant.name,
                grant.server.as_deref(),
                grant.origin.as_deref(),
                &grant.paths,
            )?;
            allowed.with_grant(&grant.name, &grant.flow, &grant.purpose, places)
        })?;
        let pin = Pin {
            from: Whence::parse(&raw.from)?,
            component: Digest::parse(&raw.component)?,
            schema: Digest::parse(&raw.schema)?,
        };
        Ok(Self { allowed, pin })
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
            allowed: Allowed::new(name, origins)?,
            pin,
        })
    }

    /// What it may reach, which the host checks each request against.
    #[must_use]
    pub fn allowed(&self) -> &Allowed {
        &self.allowed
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
            allowed: self.allowed.with_link(name)?,
            pin: self.pin.clone(),
        })
    }

    /// This manifest without the credential `name`.
    #[must_use]
    pub fn without_credential(&self, name: &str) -> Self {
        Self {
            allowed: self.allowed.without_credential(name),
            pin: self.pin.clone(),
        }
    }

    /// This manifest allowed `origin` too.
    #[must_use]
    pub fn with_origin(&self, origin: Origin) -> Self {
        Self {
            allowed: self.allowed.with_origin(origin),
            pin: self.pin.clone(),
        }
    }

    #[must_use]
    pub fn name(&self) -> &PluginName {
        self.allowed.name()
    }

    #[must_use]
    pub fn allows(&self, origin: &Origin) -> bool {
        self.allowed.allows(origin)
    }

    pub fn origins(&self) -> impl Iterator<Item = &Origin> {
        self.allowed.origins()
    }

    #[must_use]
    pub fn declared(&self, name: &str) -> Option<&CredentialName> {
        self.allowed.declared(name)
    }

    pub fn credentials(&self) -> impl Iterator<Item = &CredentialName> {
        self.allowed.credentials()
    }

    #[must_use]
    pub fn ran(&self) -> SourceKey {
        self.allowed.ran()
    }

    #[must_use]
    pub fn link(&self, credential: &CredentialName) -> SourceKey {
        self.allowed.link(credential)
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

    const MAIL: &str = r#"
        [[plugins]]
        name = "mail"
        from = "data:plugins/mail"
        component = "sha256:0000000000000000000000000000000000000000000000000000000000000000"
        schema = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
        origins = ["https://api.example.test"]
        servers = ["imap.example.test:993", "smtp.example.test:587"]
        credentials = ["PLUGIN_MAIL_FEED"]

        [[plugins.grants]]
        name = "PLUGIN_MAIL_READ"
        flow = "device-code"
        purpose = ["read"]
        server = "imap.example.test:993"

        [[plugins.grants]]
        name = "PLUGIN_MAIL_SEND"
        flow = "password"
        purpose = ["send"]
        server = "smtp.example.test:587"

        [[plugins.grants]]
        name = "PLUGIN_MAIL_API"
        flow = "device-code"
        purpose = ["read", "send"]
        origin = "https://api.example.test"
        paths = ["/mail/v1/"]
    "#;

    /// A grant is the security boundary of a plugin's sign-ins: each way its table could reach
    /// past its plugin's places and namespace, or hold no purpose, is refused when the file is
    /// read.
    #[test]
    fn every_grant_outside_its_plugin_is_refused_when_the_file_is_read() {
        let manifest = parse(MAIL).expect("the mail manifest");
        let names: Vec<&str> = manifest
            .allowed()
            .grants()
            .map(|grant| grant.name().as_str())
            .collect();
        assert_eq!(
            names,
            ["PLUGIN_MAIL_API", "PLUGIN_MAIL_READ", "PLUGIN_MAIL_SEND"]
        );
        for (from, to, said) in [
            ("[\"send\"]", "[]", "declares no purpose"),
            ("[\"send\"]", "[\"write\"]", "is not a purpose"),
            ("\"password\"", "\"auth-code\"", "not a flow"),
            (
                "server = \"smtp.example.test:587\"",
                "server = \"smtp.example.test:25\"",
                "which the plugin does not declare",
            ),
            (
                "origin = \"https://api.example.test\"",
                "origin = \"https://www.example.test\"",
                "which the plugin does not declare",
            ),
            (
                "server = \"imap.example.test:993\"\n",
                "server = \"imap.example.test:993\"\norigin = \"https://api.example.test\"\n",
                "must name one server",
            ),
            (
                "paths = [\"/mail/v1/\"]",
                "paths = []",
                "must name one server",
            ),
            ("\"/mail/v1/\"", "\"/mail/../\"", "not a path prefix"),
            ("\"PLUGIN_MAIL_READ\"", "\"MODEL_TOKEN\"", "must start with"),
            (
                "\"PLUGIN_MAIL_SEND\"",
                "\"PLUGIN_MAIL_FEED\"",
                "declared twice",
            ),
            (
                "\"PLUGIN_MAIL_SEND\"",
                "\"PLUGIN_MAIL_READ\"",
                "declared twice",
            ),
            (
                "\"smtp.example.test:587\"]",
                "\"smtp.example.test\"]",
                "not a server",
            ),
            (
                "\"smtp.example.test:587\"]",
                "\"imap.example.test:993\"]",
                "declared twice as a server",
            ),
            (
                "flow = \"password\"",
                "flow = \"password\"\nsecret = \"x\"",
                "unknown field",
            ),
        ] {
            let toml = MAIL.replacen(from, to, 1);
            assert_ne!(toml, MAIL, "{from:?} is not in the fixture");
            let refused = parse(&toml).expect_err(&format!("{from:?} -> {to:?}"));
            assert!(refused.contains(said), "{from:?} -> {to:?}: {refused}");
        }
    }
}
