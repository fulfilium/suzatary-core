//! What a plugin is allowed, as the tables of an instance's `[[plugins]]` and of a tape spell it.

use serde::Deserialize;

use super::{Allowed, Places, RawSubmission};
use suzatary_grant::RawFlow;
use suzatary_health::health::plugin::ManifestError;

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
}

/// One `[[plugins.reach]]` table as the file spells it: an origin and the paths under which a
/// plugin may reach it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawReach {
    origin: String,
    paths: Vec<String>,
}

/// One `[[plugins.grants]]` table as the file spells it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawGrant {
    name: String,
    flow: RawFlow,
    purpose: Vec<String>,
    #[serde(default)]
    parts: Vec<String>,
    server: Option<String>,
    origin: Option<String>,
    #[serde(default)]
    paths: Vec<String>,
}

impl Declared {
    /// The plugin `name` with everything declared, through the checks the instance file's tables
    /// go through.
    ///
    /// # Errors
    /// The first [`ManifestError`] a table is refused with.
    pub fn allowed(self, name: &str) -> Result<Allowed, ManifestError> {
        let origins: Vec<&str> = self.origins.iter().map(String::as_str).collect();
        let allowed = Allowed::new(name, &origins)?;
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
        let allowed = self
            .grants
            .into_iter()
            .try_fold(allowed, |allowed, grant| {
                let places = Places::parse(
                    &grant.name,
                    grant.server.as_deref(),
                    grant.origin.as_deref(),
                    &grant.paths,
                )?;
                let flow = grant.flow.declare(allowed.name(), &grant.name)?;
                allowed.with_grant(&grant.name, flow, &grant.purpose, &grant.parts, places)
            })?;
        match self.submission {
            Some(raw) => allowed.with_submission(raw),
            None => Ok(allowed),
        }
    }
}

impl RawGrant {
    /// Whether the credential `name` belongs to this grant: its own name, or the client id or
    /// secret its flow signs in with. A manifest does not lend these to the component, so a tape
    /// does not either.
    #[must_use]
    pub fn owns(&self, name: &str) -> bool {
        self.name == name || self.flow.names_client(name)
    }
}
