//! The device-code flow's grant (RFC 8628), as a bundle declares it. The owner signs in once at a
//! provider's page; the box keeps the refresh token that came of it, and this flow trades that
//! token for an access token at the token endpoint the bundle names.

use suzatary_health::health::plugin::{ManifestError, PluginUrl};
use suzatary_mail::mail::oauth::FormPost;

use crate::{ClientId, RefreshToken, declared};

/// A device-code flow, as a grant declares it. The grant's secret is the refresh token alone, as
/// the provider printed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceCode {
    token: PluginUrl,
    client: ClientId,
    scope: String,
}

impl DeviceCode {
    /// The flow of the grant `grant`. The client is public, so its id is data here and there is
    /// no secret.
    ///
    /// # Errors
    /// [`ManifestError::FlowData`] for a token endpoint that is not https or loopback, a client
    /// id that is not one printable token, or a scope that is not printable text.
    pub fn declare(
        grant: &str,
        token: &str,
        client_id: &str,
        scope: &str,
    ) -> Result<Self, ManifestError> {
        let refused = |why: String| ManifestError::FlowData {
            grant: grant.to_owned(),
            why,
        };
        Ok(Self {
            token: declared::endpoint(token).map_err(&refused)?,
            client: ClientId::parse(client_id)
                .ok_or_else(|| refused("the client id is not one printable token".to_owned()))?,
            scope: declared::scope(scope).map_err(&refused)?,
        })
    }

    /// A flow at `https://login.example.test/token`, for the tests of what holds one.
    #[cfg(any(test, feature = "nothing"))]
    #[must_use]
    pub fn known() -> Self {
        Self::declare("G", "https://login.example.test/token", "client-1", "scope").expect("a flow")
    }

    /// The token endpoint, the only place the refresh token is sent.
    #[must_use]
    pub fn token(&self) -> &PluginUrl {
        &self.token
    }

    /// The token request that trades `refresh` for an access token.
    #[must_use]
    pub fn refresh(&self, refresh: &RefreshToken) -> FormPost {
        FormPost {
            url: self.token.to_string(),
            form: [
                ("grant_type", "refresh_token"),
                ("client_id", self.client.as_str()),
                ("refresh_token", refresh.expose()),
                ("scope", &self.scope),
            ]
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flow_names_a_confidential_endpoint_a_client_and_a_plain_scope() {
        for (token, client, scope) in [
            ("http://login.example.test/token", "c", "s"),
            ("https://login.example.test/token", "", "s"),
            ("https://login.example.test/token", "a b", "s"),
            ("https://login.example.test/token", "c", ""),
            ("https://login.example.test/token", "c", "a\nb"),
        ] {
            assert!(
                DeviceCode::declare("G", token, client, scope).is_err(),
                "{token} {client:?} {scope:?}"
            );
        }
        assert!(DeviceCode::declare("G", "http://127.0.0.1:9/token", "c", "s").is_ok());
    }
}
