//! What a plugin may reach: its name, the origins it may ask and the credentials it may name.

use std::collections::BTreeSet;

use suzatary_health::health::SourceKey;
use suzatary_health::health::plugin::{CredentialName, ManifestError, Origin, PluginName};

/// A plugin's grant, the one thing the host checks a request against. A [`super::Manifest`] holds
/// one beside its pin, and `plugin check` makes one from a tape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    name: PluginName,
    origins: BTreeSet<Origin>,
    credentials: BTreeSet<CredentialName>,
}

impl Grant {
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
            credentials: BTreeSet::new(),
        })
    }

    /// This grant with one more credential, refused as the file would refuse it.
    ///
    /// # Errors
    /// A name outside its namespace, or one it already declares.
    pub fn with_link(&self, name: &str) -> Result<Self, ManifestError> {
        let credential = CredentialName::parse(&self.name, name)?;
        let mut credentials = self.credentials.clone();
        if !credentials.insert(credential) {
            return Err(ManifestError::DuplicateCredential(name.to_owned()));
        }
        Ok(Self {
            credentials,
            ..self.clone()
        })
    }

    /// This grant without the credential `name`, the same grant when it declares none.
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

    /// This grant allowed `origin` too; allowing twice is allowing once.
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
