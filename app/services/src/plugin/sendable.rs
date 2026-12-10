//! A request that [`super::Rendered::admit`] let through.

use suzatary_health::health::plugin::PluginUrl;

use super::{Admitted, Headers, Sends, Verb};

/// A sink's request that the manifest allows.
#[derive(Debug)]
pub struct Sendable {
    pub(super) verb: Verb,
    pub(super) url: PluginUrl,
    pub(super) headers: Headers,
    pub(super) body: Vec<u8>,
    pub(super) grant: Option<Admitted<Sends>>,
}

impl Sendable {
    #[must_use]
    pub fn verb(&self) -> Verb {
        self.verb
    }

    #[must_use]
    pub fn url(&self) -> &PluginUrl {
        &self.url
    }

    #[must_use]
    pub fn headers(&self) -> &Headers {
        &self.headers
    }

    #[must_use]
    pub fn body(&self) -> &[u8] {
        &self.body
    }

    #[must_use]
    pub fn grant(&self) -> Option<&Admitted<Sends>> {
        self.grant.as_ref()
    }
}
