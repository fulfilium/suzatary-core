//! What a plugin is allowed: its name, the origins (whole or under path prefixes) and servers it
//! may reach, the headers it may send, the links it may name and its grants.

use std::collections::{BTreeMap, BTreeSet};

use suzatary_health::health::SourceKey;
use suzatary_health::health::plugin::{
    CredentialName, HeaderName, ManifestError, Origin, PluginName, PluginUrl, Refusal, Server,
};

use suzatary_grant::{AuthCode, Flow};

use super::{Grant, Places, Prefixes, RawSubmission, Reach, Reaches, Submitting};

/// The one thing the host checks a plugin's requests against. A [`super::Manifest`] holds one
/// beside its pin, and `plugin check` makes one from a tape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Allowed {
    name: PluginName,
    origins: BTreeMap<Origin, Reach>,
    headers: BTreeSet<HeaderName>,
    servers: BTreeSet<Server>,
    credentials: BTreeSet<CredentialName>,
    grants: BTreeMap<CredentialName, Grant>,
    submission: Option<Submitting>,
    reaches: Reaches,
}

impl Allowed {
    /// `name` allowed every path of `origins`, with no credential.
    ///
    /// # Errors
    /// A name or an origin the instance file would refuse, or an origin twice.
    pub fn new(name: &str, origins: &[&str]) -> Result<Self, ManifestError> {
        let mut allowed = Self {
            name: PluginName::parse(name)?,
            origins: BTreeMap::new(),
            headers: BTreeSet::new(),
            servers: BTreeSet::new(),
            credentials: BTreeSet::new(),
            grants: BTreeMap::new(),
            submission: None,
            reaches: Reaches::Owner,
        };
        for text in origins {
            allowed = allowed.with_reach(text, None)?;
        }
        Ok(allowed)
    }

    /// This plugin allowed `origin`: every path when `paths` is `None`, else only under them.
    ///
    /// # Errors
    /// An origin or a path prefix the file would refuse, or an origin it already declares.
    pub fn with_reach(
        &self,
        origin: &str,
        paths: Option<&[String]>,
    ) -> Result<Self, ManifestError> {
        let origin = Origin::parse(origin)?;
        let reach = match paths {
            None => Reach::Whole,
            Some(paths) => Reach::Under(Prefixes::parse(paths)?),
        };
        let mut origins = self.origins.clone();
        if origins.insert(origin.clone(), reach).is_some() {
            return Err(ManifestError::DuplicateOrigin(origin.to_string()));
        }
        Ok(Self {
            origins,
            ..self.clone()
        })
    }

    /// This plugin as its manifest says whom its requests can reach.
    #[must_use]
    pub fn reaching(&self, reaches: Reaches) -> Self {
        Self {
            reaches,
            ..self.clone()
        }
    }

    /// This plugin allowed to send the header `name`.
    ///
    /// # Errors
    /// A name no plugin may declare, or one it already declares.
    pub fn with_header(&self, name: &str) -> Result<Self, ManifestError> {
        let name = HeaderName::parse(name)?;
        let mut headers = self.headers.clone();
        if !headers.insert(name.clone()) {
            return Err(ManifestError::DuplicateHeader(name.to_string()));
        }
        Ok(Self {
            headers,
            ..self.clone()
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
        flow: Flow,
        purpose: &[String],
        parts: &[String],
        places: Places,
    ) -> Result<Self, ManifestError> {
        self.holding(Grant::declare(
            &self.name, name, flow, purpose, parts, places,
        )?)
    }

    /// This plugin with a use of `declared`, another plugin's grant, for its own purpose, parts
    /// and places.
    ///
    /// # Errors
    /// What [`Self::with_grant`] refuses, but the namespace: the name is the other plugin's.
    pub(crate) fn with_shared(
        &self,
        declared: &Grant,
        purpose: &[String],
        parts: &[String],
        places: Places,
    ) -> Result<Self, ManifestError> {
        self.holding(declared.share(purpose, parts, places)?)
    }

    /// This plugin with a use of the grant `name`, which a check holds no instance to declare:
    /// [`Grant::replayed`].
    ///
    /// # Errors
    /// What [`Grant::replayed`] and [`Self::with_grant`] refuse, but the namespace.
    pub(crate) fn with_replayed(
        &self,
        name: &str,
        purpose: &[String],
        places: Places,
    ) -> Result<Self, ManifestError> {
        self.holding(Grant::replayed(name, purpose, places)?)
    }

    fn holding(&self, grant: Grant) -> Result<Self, ManifestError> {
        let name = grant.name().as_str();
        let declared = match grant.places() {
            Places::Server(server) => (self.servers.contains(server), server.to_string()),
            Places::Paths { origin, .. } => (self.origins.contains_key(origin), origin.to_string()),
        };
        if let (Flow::AuthCode(_) | Flow::JwtBearer(_), Places::Paths { origin, .. }) =
            (grant.flow(), grant.places())
            && !origin.is_confidential()
        {
            return Err(ManifestError::GrantInTheClear {
                grant: name.to_owned(),
                origin: origin.to_string(),
            });
        }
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

    /// This plugin with the submission `raw` declares, through the grants it already holds.
    ///
    /// # Errors
    /// The [`ManifestError`] that `Submitting::declare` refuses it with.
    pub(crate) fn with_submission(&self, raw: RawSubmission) -> Result<Self, ManifestError> {
        Ok(Self {
            submission: Some(Submitting::declare(self, raw)?),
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

    /// This plugin allowed every path of `origin` too, unless it already reaches it.
    #[must_use]
    pub fn with_origin(&self, origin: Origin) -> Self {
        let mut origins = self.origins.clone();
        origins.entry(origin).or_insert(Reach::Whole);
        Self {
            origins,
            ..self.clone()
        }
    }

    /// Whom its requests can reach.
    #[must_use]
    pub fn reaches(&self) -> Reaches {
        self.reaches
    }

    /// The plugin's name, and its credentials' namespace.
    #[must_use]
    pub fn name(&self) -> &PluginName {
        &self.name
    }

    /// Whether it declares `origin`, whole or under prefixes.
    #[must_use]
    pub fn allows(&self, origin: &Origin) -> bool {
        self.origins.contains_key(origin)
    }

    pub fn origins(&self) -> impl Iterator<Item = &Origin> {
        self.origins.keys()
    }

    /// Whether a request to `url` may be sent.
    ///
    /// # Errors
    /// [`Refusal::OriginNotAllowed`] for an origin it does not declare, or
    /// [`Refusal::PathNotAllowed`] for a path under none of the prefixes it declares for it.
    pub fn admit(&self, url: &PluginUrl) -> Result<(), Refusal> {
        match self.origins.get(url.origin()) {
            None => Err(Refusal::OriginNotAllowed(url.origin().clone())),
            Some(reach) if reach.admits(url) => Ok(()),
            Some(_) => Err(Refusal::PathNotAllowed(url.origin().clone())),
        }
    }

    #[must_use]
    pub(crate) fn sends(&self, name: &HeaderName) -> bool {
        self.headers.contains(name)
    }

    /// The grant a plugin named, or `None` for any name it did not declare.
    #[must_use]
    pub fn granted(&self, name: &str) -> Option<&Grant> {
        self.grants
            .values()
            .find(|grant| grant.name().as_str() == name)
    }

    /// The declared credential a plugin named, or `None` for any name it did not declare,
    /// including every name outside its namespace.
    #[must_use]
    pub fn declared(&self, name: &str) -> Option<&CredentialName> {
        self.credentials
            .iter()
            .find(|declared| declared.as_str() == name)
    }

    pub fn credentials(&self) -> impl Iterator<Item = &CredentialName> {
        self.credentials.iter()
    }

    /// How its account submits mail, if it declares that.
    #[must_use]
    pub fn submission(&self) -> Option<&Submitting> {
        self.submission.as_ref()
    }

    pub fn grants(&self) -> impl Iterator<Item = &Grant> {
        self.grants.values()
    }

    /// Whether a grant of `other` has the name of one declared here: the two tables then use one
    /// account.
    #[must_use]
    pub fn shares_a_grant(&self, other: &Self) -> bool {
        (self.grants()).any(|grant| other.granted(grant.name().as_str()).is_some())
    }

    /// The one grant a browser signs in, which no slot names.
    #[must_use]
    pub fn auth_code_grant(&self) -> Option<(&Grant, &AuthCode)> {
        self.grants().find_map(|grant| match grant.flow() {
            Flow::AuthCode(flow) => Some((grant, &**flow)),
            Flow::Password | Flow::DeviceCode(_) | Flow::JwtBearer(_) => None,
        })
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
