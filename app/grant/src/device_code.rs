//! The device-code flow's grant (RFC 8628), as a bundle declares it. The owner signs in once at a
//! provider's page; the box keeps the refresh token that came of it, and this flow trades that
//! token for an access token at the token endpoint the bundle names.

use suzatary_health::health::plugin::{ManifestError, PluginUrl};
use suzatary_mail::mail::oauth::{DeviceCode as Issued, FormPost};

use crate::{ClientId, RefreshToken, declared};

/// A device-code flow, as a grant declares it. The grant's secret is the refresh token alone, as
/// the provider printed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceCode {
    device: PluginUrl,
    token: PluginUrl,
    client: ClientId,
    scope: String,
}

impl DeviceCode {
    /// The flow of the grant `grant`. The client is public, so its id is data here and there is
    /// no secret.
    ///
    /// # Errors
    /// [`ManifestError::FlowData`] for a device or token endpoint that is not https or loopback,
    /// a client id that is not one printable token, or a scope that is not printable text.
    pub fn declare(
        grant: &str,
        (device, token): (&str, &str),
        client_id: &str,
        scope: &str,
    ) -> Result<Self, ManifestError> {
        let refused = |why: String| ManifestError::FlowData {
            grant: grant.to_owned(),
            why,
        };
        Ok(Self {
            device: declared::endpoint(device).map_err(&refused)?,
            token: declared::endpoint(token).map_err(&refused)?,
            client: ClientId::parse(client_id)
                .ok_or_else(|| refused("the client id is not one printable token".to_owned()))?,
            scope: declared::scope(scope).map_err(&refused)?,
        })
    }

    /// The flow a check stands in for a grant of the instance it does not hold: a token endpoint
    /// at `https://login.example.test/token`, which a tape answers.
    #[must_use]
    pub fn replayed() -> Self {
        Self::declare(
            "G",
            (
                "https://login.example.test/devicecode",
                "https://login.example.test/token",
            ),
            "client-1",
            "scope",
        )
        .expect("a flow")
    }

    /// The token endpoint, the only place the refresh token is sent.
    #[must_use]
    pub fn token(&self) -> &PluginUrl {
        &self.token
    }

    /// The device endpoint, where a sign-in asks for its code.
    #[must_use]
    pub fn device(&self) -> &PluginUrl {
        &self.device
    }

    /// The request that asks the device endpoint for a code to show the owner.
    #[must_use]
    pub fn begin(&self) -> FormPost {
        post(
            &self.device,
            [("client_id", self.client.as_str()), ("scope", &self.scope)],
        )
    }

    /// The request that asks the token endpoint whether the owner has typed `code` yet.
    #[must_use]
    pub fn poll(&self, code: &Issued) -> FormPost {
        post(
            &self.token,
            [
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", self.client.as_str()),
                ("device_code", code.device_code.expose()),
            ],
        )
    }

    /// The token request that trades `refresh` for an access token.
    #[must_use]
    pub fn refresh(&self, refresh: &RefreshToken) -> FormPost {
        post(
            &self.token,
            [
                ("grant_type", "refresh_token"),
                ("client_id", self.client.as_str()),
                ("refresh_token", refresh.expose()),
                ("scope", &self.scope),
            ],
        )
    }
}

fn post<const N: usize>(url: &PluginUrl, form: [(&str, &str); N]) -> FormPost {
    FormPost {
        url: url.to_string(),
        form: form
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flow_names_a_client_of_one_printable_token() {
        for client in ["", "a b"] {
            let endpoints = (
                "https://login.example.test/devicecode",
                "https://login.example.test/token",
            );
            assert!(
                DeviceCode::declare("G", endpoints, client, "s").is_err(),
                "{client:?}"
            );
        }
    }
}
