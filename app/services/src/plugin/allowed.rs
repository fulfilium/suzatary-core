//! What a plugin is allowed: its name, the origins and servers it may reach, the links it may
//! name and its grants.

use std::collections::{BTreeMap, BTreeSet};

use suzatary_health::health::SourceKey;
use suzatary_health::health::plugin::{CredentialName, ManifestError, Origin, PluginName, Server};

use super::{Grant, Places};

/// The one thing the host checks a plugin's requests against. A [`super::Manifest`] holds one
/// beside its pin, and `plugin check` makes one from a tape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Allowed {
    name: PluginName,
    origins: BTreeSet<Origin>,
    servers: BTreeSet<Server>,
    credentials: BTreeSet<CredentialName>,
    grants: BTreeMap<CredentialName, Grant>,
}

impl Allowed {
    /// `name` allowed `origins`, with no credential.
    ///
    /// # Errors
    /// A name or an origin the instance file would refuse, or an origin twice.
    pub fn new(name: &str, origins: &[&str]) -> Result<Self, ManifestError> {
        let name = PluginName::parse(name)?;
        let mut allowed = BTreeSet::new();
        for text in origins {
            let origin = Origin::parse(text)?;
            if !allowed.insert(origin.clone()) {
                return Err(ManifestError::DuplicateOrigin(origin.to_string()));
            }
        }
        Ok(Self {
            name,
            origins: allowed,
            servers: BTreeSet::new(),
            credentials: BTreeSet::new(),
            grants: BTreeMap::new(),
        })
    }

    /// This plugin allowed one more server.
    ///
    /// # Errors
    /// Not `host:port`, or a server it already declares.
    pub fn with_server(&self, text: &str) -> Result<Self, ManifestError> {
        let server = Server::parse(text)?;
        let mut servers = self.servers.clone();
        if !servers.insert(server.clone()) {
            return Err(ManifestError::DuplicateServer(server.to_string()));
        }
        Ok(Self {
            servers,
            ..self.clone()
        })
    }

    /// This plugin with one more grant, inside its own namespace and its declared places.
    ///
    /// # Errors
    /// A grant the manifest's table would be refused with: a name outside the namespace or
    /// already declared as a link or a grant, a flow or purpose it does not hold, or a place the
    /// plugin does not declare.
    pub fn with_grant(
        &self,
        name: &str,
        flow: &str,
        purpose: &[String],
        places: Places,
    ) -> Result<Self, ManifestError> {
        let grant = Grant::declare(&self.name, name, flow, purpose, places)?;
        let declared = match grant.places() {
            Places::Server(server) => (self.servers.contains(server), server.to_string()),
            Places::Paths { origin, .. } => (self.origins.contains(origin), origin.to_string()),
        };
        if let (false, place) = declared {
            return Err(ManifestError::UndeclaredPlace {
                grant: name.to_owned(),
                place,
            });
        }
        if self.credentials.contains(grant.name()) || self.grants.contains_key(grant.name()) {
            return Err(ManifestError::DuplicateCredential(name.to_owned()));
        }
        let mut grants = self.grants.clone();
        grants.insert(grant.name().clone(), grant);
        Ok(Self {
            grants,
            ..self.clone()
        })
    }

    /// This plugin with one more link, refused as the file would refuse it.
    ///
    /// # Errors
    /// A name outside its namespace, or one it already declares.
    pub fn with_link(&self, name: &str) -> Result<Self, ManifestError> {
        let credential = CredentialName::parse(&self.name, name)?;
        let mut credentials = self.credentials.clone();
        if self.grants.contains_key(&credential) || !credentials.insert(credential) {
            return Err(ManifestError::DuplicateCredential(name.to_owned()));
        }
        Ok(Self {
            credentials,
            ..self.clone()
        })
    }

    /// This plugin without the link `name`, the same when it declares none.
    #[must_use]
    pub fn without_credential(&self, name: &str) -> Self {
        Self {
            credentials: self
                .credentials
                .iter()
                .filter(|declared| declared.as_str() != name)
                .cloned()
                .collect(),
            ..self.clone()
        }
    }

    /// This plugin allowed `origin` too; allowing twice is allowing once.
    #[must_use]
    pub fn with_origin(&self, origin: Origin) -> Self {
        let mut origins = self.origins.clone();
        origins.insert(origin);
        Self {
            origins,
            ..self.clone()
        }
    }

    /// The plugin's name, and its credentials' namespace.
    #[must_use]
    pub fn name(&self) -> &PluginName {
        &self.name
    }

    /// Whether a request to `origin` may be sent at all.
    #[must_use]
    pub fn allows(&self, origin: &Origin) -> bool {
        self.origins.contains(origin)
    }

    /// Every origin it may reach.
    pub fn origins(&self) -> impl Iterator<Item = &Origin> {
        self.origins.iter()
    }

    /// The declared credential a plugin named, or `None` for any name it did not declare,
    /// including every name outside its namespace.
    #[must_use]
    pub fn declared(&self, name: &str) -> Option<&CredentialName> {
        self.credentials
            .iter()
            .find(|declared| declared.as_str() == name)
    }

    /// Every credential it declares.
    pub fn credentials(&self) -> impl Iterator<Item = &CredentialName> {
        self.credentials.iter()
    }

    /// Every grant it declares, by name.
    pub fn grants(&self) -> impl Iterator<Item = &Grant> {
        self.grants.values()
    }

    /// The source its runs are recorded under.
    #[must_use]
    pub fn ran(&self) -> SourceKey {
        SourceKey::Plugin(self.name.clone())
    }

    /// The source the fetches of its `credential`'s link are recorded under.
    #[must_use]
    pub fn link(&self, credential: &CredentialName) -> SourceKey {
        SourceKey::Link {
            plugin: self.name.clone(),
            credential: credential.clone(),
        }
    }
}
