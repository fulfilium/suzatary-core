//! What a plugin is allowed, as the tables of an instance's `[[plugins]]` and of a tape spell it.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::{Allowed, Grant, Places, RawSubmission, Reaches};
use suzatary_grant::RawFlow;
use suzatary_health::health::plugin::{ManifestError, PluginName};

/// The tables that declare a plugin's reach, in the order [`Declared::allowed`] applies them.
#[derive(Debug, Default)]
pub struct Declared {
    pub origins: Vec<String>,
    pub reach: Vec<RawReach>,
    pub headers: Vec<String>,
    pub servers: Vec<String>,
    pub credentials: Vec<String>,
    pub grants: Vec<RawGrant>,
    pub submission: Option<RawSubmission>,
    pub reaches: Reaches,
}

/// One `[[plugins.reach]]` table as the file spells it: an origin and the paths under which a
/// plugin may reach it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawReach {
    origin: String,
    paths: Vec<String>,
}

/// One `[[plugins.grants]]` table as the file spells it. With a `flow` it declares a grant in
/// its plugin's namespace; without one it names a grant another plugin of the instance declares.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawGrant {
    name: String,
    flow: Option<RawFlow>,
    purpose: Vec<String>,
    #[serde(default)]
    parts: Vec<String>,
    server: Option<String>,
    origin: Option<String>,
    #[serde(default)]
    paths: Vec<String>,
}

/// A plugin with every table applied but the grants it names and does not declare, and the
/// submission, which may send through one of those.
#[derive(Debug)]
pub(crate) struct Unshared {
    allowed: Allowed,
    named: Vec<RawGrant>,
    submission: Option<RawSubmission>,
}

/// What a table without a flow names: the grants the plugins of an instance declare, by name, or,
/// for a check that reads no instance, the grants it stands in for.
#[derive(Debug)]
pub(crate) enum Shared {
    Instance(BTreeMap<String, Grant>),
    /// Each name is a grant of the instance the tape stands for, signed in by the tape's answers.
    Replayed,
}

impl Declared {
    /// The plugin `name` alone, with everything declared, through the checks the instance file's
    /// tables go through, but that a table without a flow names a grant of the instance the
    /// tape stands for: the tape's answers sign it in, and its origin, paths and purpose hold.
    ///
    /// # Errors
    /// The first [`ManifestError`] a table is refused with.
    pub fn allowed(self, name: &str) -> Result<Allowed, ManifestError> {
        self.unshared(name, &PluginName::parse(name)?)?
            .sharing(&Shared::Replayed)
    }

    /// The plugin `name` of the bundle `bundle`, with every table applied but those naming another
    /// plugin's grant. The client of an authorization-code grant is named in the bundle's namespace.
    pub(crate) fn unshared(
        self,
        name: &str,
        bundle: &PluginName,
    ) -> Result<Unshared, ManifestError> {
        let origins: Vec<&str> = self.origins.iter().map(String::as_str).collect();
        let allowed = Allowed::new(name, &origins)?.reaching(self.reaches);
        let allowed = self.reach.iter().try_fold(allowed, |allowed, reach| {
            allowed.with_reach(&reach.origin, Some(&reach.paths))
        })?;
        let allowed = self
            .headers
            .iter()
            .try_fold(allowed, |allowed, header| allowed.with_header(header))?;
        let allowed = self
            .servers
            .iter()
            .try_fold(allowed, |allowed, server| allowed.with_server(server))?;
        let allowed = self
            .credentials
            .iter()
            .try_fold(allowed, |allowed, credential| allowed.with_link(credential))?;
        let mut allowed = allowed;
        let mut named = Vec::new();
        for mut grant in self.grants {
            match grant.flow.take() {
                Some(flow) => {
                    let flow = flow.declare(bundle, &grant.name)?;
                    let places = grant.places()?;
                    allowed = allowed.with_grant(
                        &grant.name,
                        flow,
                        &grant.purpose,
                        &grant.parts,
                        places,
                    )?;
                }
                None => named.push(grant),
            }
        }
        Ok(Unshared {
            allowed,
            named,
            submission: self.submission,
        })
    }
}

impl Unshared {
    pub(crate) fn name(&self) -> &PluginName {
        self.allowed.name()
    }

    /// The plugin with each grant it names taken from `shared`, then its submission.
    ///
    /// # Errors
    /// [`ManifestError::NoSuchGrant`] for a name `shared` does not hold;
    /// [`ManifestError::DuplicateCredential`] for one this plugin declares itself; the
    /// [`ManifestError`] a use or the submission is refused with.
    pub(crate) fn sharing(self, shared: &Shared) -> Result<Allowed, ManifestError> {
        let allowed =
            self.named
                .into_iter()
                .try_fold(self.allowed, |allowed, grant| match shared {
                    Shared::Instance(declared) => {
                        let declared = declared
                            .get(&grant.name)
                            .ok_or_else(|| ManifestError::NoSuchGrant(grant.name.clone()))?;
                        allowed.with_shared(declared, &grant.purpose, &grant.parts, grant.places()?)
                    }
                    Shared::Replayed => {
                        allowed.with_replayed(&grant.name, &grant.purpose, grant.places()?)
                    }
                })?;
        match self.submission {
            Some(raw) => allowed.with_submission(raw),
            None => Ok(allowed),
        }
    }
}

impl Shared {
    /// The grants `plugins` declare. Each name is in one plugin's namespace, so plugins of
    /// distinct names declare distinct grants.
    pub(crate) fn of<'a>(plugins: impl IntoIterator<Item = &'a Unshared>) -> Self {
        Self::Instance(
            plugins
                .into_iter()
                .flat_map(|plugin| plugin.allowed.grants())
                .map(|grant| (grant.name().to_string(), grant.clone()))
                .collect(),
        )
    }
}

impl RawGrant {
    /// Whether the credential `name` belongs to this grant: its own name, or the client id or
    /// secret its flow signs in with. A manifest does not lend these to the component, so a tape
    /// does not either.
    #[must_use]
    pub fn owns(&self, name: &str) -> bool {
        self.name == name
            || self
                .flow
                .as_ref()
                .is_some_and(|flow| flow.names_client(name))
    }

    fn places(&self) -> Result<Places, ManifestError> {
        Places::parse(
            &self.name,
            self.server.as_deref(),
            self.origin.as_deref(),
            &self.paths,
        )
    }
}
