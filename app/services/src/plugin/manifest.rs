//! A plugin as an instance declares it: what it is allowed, and the bundle it runs, pinned by
//! digest.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Deserializer};

use super::RawSubmission;
use super::declared::{Declared, RawGrant, RawReach, Shared, Unshared};
use super::{Allowed, Digest, Reaches, Whence};
use suzatary_health::health::SourceKey;
use suzatary_health::health::plugin::{CredentialName, ManifestError, Origin, PluginName};

/// One `[[plugins]]` table, parsed: what the plugin is allowed, and where its bundle comes from
/// with the digest of each file the box loads of it.
///
/// [`manifests`] and [`Manifest::from_table`] read one from text, so it holds no place,
/// credential or grant the instance's tables did not declare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    allowed: Allowed,
    pin: Pin,
}

/// The bundle a manifest runs: bytes with another digest are never loaded. A table that
/// declares a `schema` is one of the worlds that write a table; one that declares none is a
/// lookup, which has no table to describe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pin {
    Table {
        from: Whence,
        component: Digest,
        schema: Digest,
    },
    Lookup {
        from: Whence,
        component: Digest,
    },
}

impl Pin {
    #[must_use]
    pub fn from(&self) -> &Whence {
        match self {
            Self::Table { from, .. } | Self::Lookup { from, .. } => from,
        }
    }

    #[must_use]
    pub fn component(&self) -> &Digest {
        match self {
            Self::Table { component, .. } | Self::Lookup { component, .. } => component,
        }
    }

    /// The keys a `[[plugins]]` table spells this pin by: a lookup has no `schema`.
    #[must_use]
    pub fn spelled(&self) -> Vec<(&'static str, String)> {
        let mut keys = vec![
            ("from", self.from().to_string()),
            ("component", self.component().to_string()),
        ];
        if let Self::Table { schema, .. } = self {
            keys.push(("schema", schema.to_string()));
        }
        keys
    }
}

/// The table as the file spells it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    name: String,
    from: String,
    component: String,
    schema: Option<String>,
    #[serde(default)]
    origins: Vec<String>,
    #[serde(default)]
    reach: Vec<RawReach>,
    #[serde(default)]
    headers: Vec<String>,
    #[serde(default)]
    servers: Vec<String>,
    #[serde(default)]
    credentials: Vec<String>,
    #[serde(default)]
    grants: Vec<RawGrant>,
    submission: Option<RawSubmission>,
    #[serde(default)]
    reaches: Reaches,
}

/// An instance's `[[plugins]]`, as `#[serde(deserialize_with)]` reads them: each name once, and
/// each grant a table names without a flow taken from the plugin that declares it.
///
/// # Errors
/// The first [`ManifestError`] a table is refused with.
pub fn manifests<'de, D: Deserializer<'de>>(tables: D) -> Result<Vec<Manifest>, D::Error> {
    let raws = Vec::<Raw>::deserialize(tables)?;
    Manifest::all(raws).map_err(serde::de::Error::custom)
}

impl Manifest {
    fn all(raws: Vec<Raw>) -> Result<Vec<Self>, ManifestError> {
        let unshared = raws
            .into_iter()
            .map(Raw::unshared)
            .collect::<Result<Vec<(Unshared, Pin)>, ManifestError>>()?;
        let mut names = BTreeSet::new();
        if let Some((twice, _)) = unshared
            .iter()
            .find(|(plugin, _)| !names.insert(plugin.name().clone()))
        {
            return Err(ManifestError::DuplicatePlugin(twice.name().to_string()));
        }
        let shared = Shared::of(unshared.iter().map(|(plugin, _)| plugin));
        unshared
            .into_iter()
            .map(|(plugin, pin)| {
                Ok(Self {
                    allowed: plugin.sharing(&shared)?,
                    pin,
                })
            })
            .collect()
    }
}

impl Raw {
    fn unshared(self) -> Result<(Unshared, Pin), ManifestError> {
        let from = Whence::parse(&self.from)?;
        let unshared = Declared {
            origins: self.origins,
            reach: self.reach,
            headers: self.headers,
            servers: self.servers,
            credentials: self.credentials,
            grants: self.grants,
            submission: self.submission,
            reaches: self.reaches,
        }
        .unshared(&self.name, from.bundle())?;
        let component = Digest::parse(&self.component)?;
        let pin = match self.schema {
            Some(schema) => Pin::Table {
                from,
                component,
                schema: Digest::parse(&schema)?,
            },
            None => Pin::Lookup { from, component },
        };
        Ok((unshared, pin))
    }
}

/// Test support: a pin of no bundle's files, which only a run that never loads it can hold.
#[cfg(any(test, feature = "nothing"))]
impl Pin {
    #[must_use]
    pub fn of_nothing(from: Whence) -> Self {
        Self::Table {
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
    /// The manifest of `pin` with no credential, as a template declares it.
    ///
    /// # Errors
    /// The [`ManifestError`] the file's table would get.
    pub fn declare(name: &str, pin: Pin, origins: &[&str]) -> Result<Self, ManifestError> {
        Ok(Self {
            allowed: Allowed::new(name, origins)?,
            pin,
        })
    }

    /// # Errors
    /// A [`ManifestError`].
    pub fn from_table(table: toml::Table) -> Result<Self, ManifestError> {
        let raw = Raw::deserialize(toml::Value::Table(table))
            .map_err(|failed| ManifestError::SetupTable(failed.message().to_owned()))?;
        let (unshared, pin) = raw.unshared()?;
        Ok(Self {
            allowed: unshared.sharing(&Shared::Instance(BTreeMap::new()))?,
            pin,
        })
    }

    /// What it may reach, which the host checks each request against.
    #[must_use]
    pub fn allowed(&self) -> &Allowed {
        &self.allowed
    }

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

    #[must_use]
    pub fn without_credential(&self, name: &str) -> Self {
        Self {
            allowed: self.allowed.without_credential(name),
            pin: self.pin.clone(),
        }
    }

    #[must_use]
    pub fn with_origin(&self, origin: Origin) -> Self {
        Self {
            allowed: self.allowed.with_origin(origin),
            pin: self.pin.clone(),
        }
    }

    /// The table's own name, never its bundle's (`pin().from()`): its namespace and its cursor.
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
pub(super) mod tests {
    use super::super::Submitting;
    use super::*;
    use suzatary_grant::Flow;
    use suzatary_health::health::plugin::{HeaderName, PluginUrl, Refusal};

    #[derive(Debug, Deserialize)]
    struct Instance {
        #[serde(deserialize_with = "manifests")]
        plugins: Vec<Manifest>,
    }

    pub(in super::super) fn parse_all(toml: &str) -> Result<Vec<Manifest>, String> {
        toml::from_str::<Instance>(toml)
            .map(|instance| instance.plugins)
            .map_err(|failed| failed.message().to_owned())
    }

    fn parse(toml: &str) -> Result<Manifest, String> {
        parse_all(toml).map(|mut plugins| plugins.remove(0))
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
        flow = { kind = "device-code", token = "https://login.example.test/token", device = "https://login.example.test/devicecode", client-id = "client-1", scope = "s" }
        purpose = ["read"]
        server = "imap.example.test:993"

        [[plugins.grants]]
        name = "PLUGIN_MAIL_SEND"
        flow = "password"
        purpose = ["send"]
        server = "smtp.example.test:587"

        [[plugins.grants]]
        name = "PLUGIN_MAIL_API"
        flow = { kind = "device-code", token = "https://login.example.test/token", device = "https://login.example.test/devicecode", client-id = "client-1", scope = "s" }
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
            ("\"password\"", "\"saml\"", "not a flow"),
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

    /// A reach and a header list are read as declared, and each way they could widen a plugin
    /// past its own words is refused when the file is read.
    #[test]
    fn a_reach_and_its_headers_are_read_as_declared_and_never_widened() {
        let widest = MAIL.replacen(
            "credentials = [\"PLUGIN_MAIL_FEED\"]",
            "credentials = [\"PLUGIN_MAIL_FEED\"]\nheaders = [\"Accept\", \"If-None-Match\"]",
            1,
        ) + r#"
        [[plugins.reach]]
        origin = "https://www.example.test"
        paths = ["/calendar/v3/", "/gmail/v1/"]
    "#;
        let manifest = parse(&widest).expect("a manifest with a reach");
        let url = |text: &str| PluginUrl::parse(text).expect("a url");
        let allowed = manifest.allowed();
        assert!(
            allowed
                .admit(&url("https://www.example.test/gmail/v1/users"))
                .is_ok()
        );
        assert_eq!(
            allowed.admit(&url("https://www.example.test/storage/v1/b")),
            Err(Refusal::PathNotAllowed(
                Origin::parse("https://www.example.test").expect("an origin")
            ))
        );
        assert!(
            allowed
                .admit(&url("https://api.example.test/anything"))
                .is_ok()
        );
        for name in ["accept", "if-none-match"] {
            assert!(
                allowed.sends(&HeaderName::parse(name).expect("a name")),
                "{name}"
            );
        }
        assert!(!allowed.sends(&HeaderName::parse("x-other").expect("a name")));
        for (from, to, said) in [
            (
                "\"Accept\"",
                "\"Authorization\"",
                "not a header a plugin may declare",
            ),
            ("\"If-None-Match\"", "\"ACCEPT\"", "declared twice"),
            (
                "origin = \"https://www.example.test\"\n        paths",
                "origin = \"https://api.example.test\"\n        paths",
                "allowed twice",
            ),
            (
                "[\"/calendar/v3/\", \"/gmail/v1/\"]",
                "[]",
                "not a path prefix",
            ),
            ("\"/gmail/v1/\"", "\"/gmail/v1\"", "not a path prefix"),
        ] {
            let toml = widest.replacen(from, to, 1);
            assert_ne!(toml, widest, "{from:?} is not in the fixture");
            let refused = parse(&toml).expect_err(&format!("{from:?} -> {to:?}"));
            assert!(refused.contains(said), "{from:?} -> {to:?}: {refused}");
        }
    }

    /// A submission is a use of a grant the manifest declares: one that is undeclared, cannot
    /// send, or does not reach its server or url is refused when the file is read, by words that
    /// name the key.
    #[test]
    fn a_submission_must_be_a_send_the_manifest_grants_at_its_place() {
        let with = |table: &str| parse(&format!("{MAIL}\n[plugins.submission]\n{table}"));
        let smtp = |grant: &str, endpoint: &str| {
            format!(
                "kind = \"smtp\"\nendpoint = \"{endpoint}\"\nsecurity = \"starttls\"\ngrant = \"{grant}\""
            )
        };
        let post = |grant: &str, url: &str| {
            format!(
                "kind = \"raw-post\"\nurl = \"{url}\"\nfield = \"raw\"\nencoding = \"base64url\"\ngrant = \"{grant}\""
            )
        };
        let sends = "https://api.example.test/mail/v1/send";
        for (table, said) in [
            (
                smtp("PLUGIN_MAIL_NONE", "smtp.example.test:587"),
                "does not declare",
            ),
            (
                smtp("PLUGIN_MAIL_READ", "imap.example.test:993"),
                "not granted to send",
            ),
            (
                smtp("PLUGIN_MAIL_SEND", "smtp.example.test:465"),
                "does not reach",
            ),
            (post("PLUGIN_MAIL_NONE", sends), "does not declare"),
            (post("PLUGIN_MAIL_READ", sends), "not granted to send"),
            (
                post("PLUGIN_MAIL_API", "https://api.example.test/other/send"),
                "does not reach",
            ),
            (
                post(
                    "PLUGIN_MAIL_API",
                    "https://elsewhere.example.test/mail/v1/send",
                ),
                "does not reach",
            ),
            (
                post("PLUGIN_MAIL_API", sends).replace("raw-post", "post"),
                "unknown variant",
            ),
        ] {
            let refused = with(&table).expect_err(&table);
            assert!(refused.contains("[submission]"), "{refused}");
            assert!(refused.contains(said), "{table}: {refused}");
        }
        let smtp_at = with(&smtp("PLUGIN_MAIL_SEND", "smtp.example.test:587")).expect("smtp");
        assert!(matches!(
            smtp_at.allowed().submission(),
            Some(Submitting::Smtp { .. })
        ));
        let post_at = with(&post("PLUGIN_MAIL_API", sends)).expect("raw-post");
        assert!(matches!(
            post_at.allowed().submission(),
            Some(Submitting::RawPost { .. })
        ));
    }

    const BANK: &str = r#"
        [[plugins]]
        name = "bank"
        from = "data:plugins/bank"
        component = "sha256:0000000000000000000000000000000000000000000000000000000000000000"
        schema = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
        origins = ["https://api.example.test"]

        [[plugins.grants]]
        name = "PLUGIN_BANK_CODE"
        purpose = ["read"]
        parts = ["statements"]
        origin = "https://api.example.test"
        paths = ["/v1/"]
        [plugins.grants.flow]
        kind = "auth-code"
        authorize = "https://auth.example.test/authorize"
        token = "https://auth.example.test/token"
        client-id = "PLUGIN_BANK_CLIENT_ID"
        client-secret = "PLUGIN_BANK_CLIENT_SECRET"
        [plugins.grants.flow.extra]
        access_type = "offline"
        [[plugins.grants.flow.parts]]
        name = "statements"
        sentence = "its statements"
        scopes = ["https://api.example.test/statements"]

        [[plugins.grants]]
        name = "PLUGIN_BANK_KEY"
        purpose = ["read"]
        origin = "https://api.example.test"
        paths = ["/v1/"]
        flow = { kind = "jwt-bearer", token = "https://auth.example.test/token", scope = "https://api.example.test/statements" }

        [[plugins.grants]]
        name = "PLUGIN_BANK_DEVICE"
        purpose = ["read"]
        origin = "https://api.example.test"
        paths = ["/v1/"]
        flow = { kind = "device-code", token = "https://login.example.test/token", device = "https://login.example.test/devicecode", client-id = "client-1", scope = "https://api.example.test/statements offline_access" }
    "#;

    /// A bundle selects a sign-in flow by data, and each way its table could send a secret
    /// somewhere unconfirmed, or take the flow's own parameters, is refused when the file is read.
    #[test]
    fn a_flow_is_declared_by_data_and_never_aimed_at_an_unconfirmed_place() {
        let manifest = parse(BANK).expect("the bank manifest");
        let flows: Vec<String> = manifest
            .allowed()
            .grants()
            .map(|grant| match grant.flow() {
                Flow::AuthCode(code) => format!("auth-code {}", code.token()),
                Flow::JwtBearer(jwt) => format!("jwt-bearer {}", jwt.token()),
                Flow::DeviceCode(device) => format!("device-code {}", device.token()),
                Flow::Password => "a word".to_owned(),
            })
            .collect();
        assert_eq!(
            flows,
            [
                "auth-code https://auth.example.test/token",
                "device-code https://login.example.test/token",
                "jwt-bearer https://auth.example.test/token"
            ]
        );
        let clear = BANK.replace("https://api.example.test", "http://api.example.test");
        let refused = parse(&clear).expect_err("a bearer flow aimed at plain http");
        assert!(refused.contains("neither https nor loopback"), "{refused}");
        let local = BANK.replace("https://api.example.test", "http://127.0.0.1:9000");
        assert!(parse(&local).is_ok());
        for (from, to, said) in [
            (
                "token = \"https://auth.example.test/token\"\n        client-id",
                "token = \"http://auth.example.test/token\"\n        client-id",
                "not an https or loopback URL",
            ),
            (
                "token = \"https://login.example.test/token\"",
                "token = \"http://login.example.test/token\"",
                "not an https or loopback URL",
            ),
            (
                "authorize = \"https://auth.example.test/authorize\"",
                "authorize = \"http://auth.example.test/authorize\"",
                "not an https or loopback URL",
            ),
            (
                "\"PLUGIN_BANK_CLIENT_ID\"",
                "\"GOOGLE_CLIENT_ID\"",
                "must start with PLUGIN_BANK_",
            ),
            (
                "access_type = \"offline\"",
                "state = \"fixed\"",
                "not a parameter a flow may add",
            ),
            (
                "access_type = \"offline\"",
                "access_type = \"off line\"",
                "not a parameter a flow may add",
            ),
            (
                "kind = \"auth-code\"",
                "kind = \"saml\"",
                "did not match any variant",
            ),
            (
                "kind = \"auth-code\"",
                "kind = \"auth-code\"\n        sockets = true",
                "did not match any variant",
            ),
            (
                "scopes = [\"https://api.example.test/statements\"]",
                "scopes = []",
                "no scopes",
            ),
            (
                "scopes = [\"https://api.example.test/statements\"]",
                "scopes = [\"a b\"]",
                "no scopes",
            ),
            (
                "scope = \"https://api.example.test/statements\" }",
                "scope = \"\" }",
                "not printable text",
            ),
        ] {
            let toml = BANK.replacen(from, to, 1);
            assert_ne!(toml, BANK, "{from:?} is not in the fixture");
            let refused = parse(&toml).expect_err(&format!("{from:?} -> {to:?}"));
            assert!(refused.contains(said), "{from:?} -> {to:?}: {refused}");
        }
    }

    /// Two bundles that read one account: `mail` declares the grant, `calendar` names it.
    pub(in super::super) const ACCOUNT: &str = r#"
        [[plugins]]
        name = "mail"
        from = "data:plugins/mail"
        component = "sha256:0000000000000000000000000000000000000000000000000000000000000000"
        schema = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
        origins = ["https://api.example.test"]

        [[plugins.grants]]
        name = "PLUGIN_MAIL_ACCOUNT"
        purpose = ["read", "send"]
        parts = ["mail"]
        origin = "https://api.example.test"
        paths = ["/mail/v1/"]
        [plugins.grants.flow]
        kind = "auth-code"
        authorize = "https://auth.example.test/authorize"
        token = "https://auth.example.test/token"
        client-id = "PLUGIN_MAIL_CLIENT_ID"
        client-secret = "PLUGIN_MAIL_CLIENT_SECRET"
        [[plugins.grants.flow.parts]]
        name = "mail"
        sentence = "its mail"
        scopes = ["https://api.example.test/mail"]
        [[plugins.grants.flow.parts]]
        name = "calendar"
        sentence = "its calendars"
        scopes = ["https://api.example.test/calendar"]

        [[plugins]]
        name = "calendar"
        from = "data:plugins/calendar"
        component = "sha256:0000000000000000000000000000000000000000000000000000000000000000"
        schema = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
        origins = ["https://api.example.test"]

        [[plugins.grants]]
        name = "PLUGIN_MAIL_ACCOUNT"
        purpose = ["read"]
        parts = ["calendar"]
        origin = "https://api.example.test"
        paths = ["/calendar/v3/"]
    "#;

    /// A security boundary: a bundle that names another's grant signs in by that grant's flow
    /// and is admitted only for its own purpose, places and parts, never for those the other
    /// declares; each way its table could reach past them is refused when the file is read.
    #[test]
    fn a_shared_grant_admits_each_bundle_only_for_its_own_use() {
        use super::super::{Place, Reads, Sends, Unadmitted};
        let plugins = parse_all(ACCOUNT).expect("two bundles of one account");
        let grant = |plugin: usize| {
            plugins[plugin]
                .allowed()
                .granted("PLUGIN_MAIL_ACCOUNT")
                .expect("the account's grant")
        };
        let (mail, calendar) = (grant(0), grant(1));
        assert_eq!(calendar.flow(), mail.flow());
        let url = |text: &str| PluginUrl::parse(text).expect("a url");
        let (events, inbox) = (
            url("https://api.example.test/calendar/v3/events"),
            url("https://api.example.test/mail/v1/send"),
        );
        let place = |refused: Unadmitted| matches!(refused, Unadmitted::Place { .. });
        let purpose = |refused: Unadmitted| matches!(refused, Unadmitted::Purpose { .. });
        let read = calendar
            .admit::<Reads>(Place::Url(&events))
            .expect("its own place");
        assert_eq!(
            read.needs().parts().iter().collect::<Vec<_>>(),
            ["calendar"]
        );
        assert!(
            calendar
                .admit::<Sends>(Place::Url(&events))
                .is_err_and(purpose)
        );
        assert!(
            calendar
                .admit::<Reads>(Place::Url(&inbox))
                .is_err_and(place)
        );
        assert!(mail.admit::<Reads>(Place::Url(&events)).is_err_and(place));
        let named = "name = \"PLUGIN_MAIL_ACCOUNT\"\n        purpose = [\"read\"]";
        for (from, to, said) in [
            (
                named,
                "name = \"PLUGIN_MAIL_OTHER\"\n        purpose = [\"read\"]",
                "no other plugin",
            ),
            (
                named,
                "name = \"PLUGIN_MAIL_CLIENT_ID\"\n        purpose = [\"read\"]",
                "no other plugin",
            ),
            (
                named,
                "name = \"PLUGIN_CALENDAR_ACCOUNT\"\n        purpose = [\"read\"]",
                "no other plugin",
            ),
            (
                "parts = [\"calendar\"]",
                "parts = [\"photos\"]",
                "declares no part",
            ),
            ("parts = [\"calendar\"]", "parts = []", "names no part"),
            (
                "parts = [\"calendar\"]",
                "parts = [\"calendar\", \"calendar\"]",
                "named twice",
            ),
            ("parts = [\"mail\"]", "parts = []", "names no part"),
            (
                "paths = [\"/calendar/v3/\"]",
                "paths = [\"/calendar/v3/\"]\n        flow = \"password\"",
                "must start with PLUGIN_CALENDAR_",
            ),
            (
                "origins = [\"https://api.example.test\"]\n\n        [[plugins.grants]]\n        name = \"PLUGIN_MAIL_ACCOUNT\"\n        purpose = [\"read\"]",
                "origins = [\"https://www.example.test\"]\n\n        [[plugins.grants]]\n        name = \"PLUGIN_MAIL_ACCOUNT\"\n        purpose = [\"read\"]",
                "which the plugin does not declare",
            ),
            (
                "name = \"calendar\"\n        from",
                "name = \"mail\"\n        from",
                "declared twice",
            ),
        ] {
            let toml = ACCOUNT.replacen(from, to, 1);
            assert_ne!(toml, ACCOUNT, "{from:?} is not in the fixture");
            let refused = parse_all(&toml).expect_err(&format!("{from:?} -> {to:?}"));
            assert!(refused.contains(said), "{from:?} -> {to:?}: {refused}");
        }
        let twice = ACCOUNT.to_owned()
            + "\n        [[plugins.grants]]\n        name = \"PLUGIN_MAIL_ACCOUNT\"\n        \
               purpose = [\"read\"]\n        parts = [\"mail\"]\n        origin = \
               \"https://api.example.test\"\n        paths = [\"/mail/v1/\"]\n";
        let refused = parse_all(&twice).expect_err("one grant named twice");
        assert!(refused.contains("declared twice"), "{refused}");
    }
}
