//! How the host signs in with a grant's value: the closed set of flows a bundle selects by data.

use std::collections::BTreeMap;

use serde::Deserialize;
use suzatary_health::health::plugin::{ManifestError, PluginName};

use crate::auth_code::RawAuthCode;
use crate::{AuthCode, DeviceCode, JwtBearer, Parts};

/// How the host signs in with a grant's value. Each variant that has a provider to talk to holds
/// the endpoints, scopes and client names its bundle declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Flow {
    /// The value is a password: IMAP `LOGIN`.
    Password,
    /// The value is the refresh token the device-code flow kept.
    DeviceCode(DeviceCode),
    /// The value is a refresh token the authorization-code flow with PKCE kept.
    AuthCode(Box<AuthCode>),
    /// The value is a service account's key, which signs an assertion for a token.
    JwtBearer(JwtBearer),
}

impl Flow {
    /// The flow a manifest's word names, for the flows that declare no data, which is the password.
    ///
    /// # Errors
    /// [`ManifestError::BadFlow`] for any other word, which includes the flows that need their
    /// table.
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        match text {
            "password" => Ok(Flow::Password),
            _ => Err(ManifestError::BadFlow(text.to_owned())),
        }
    }

    /// The flow a table declares, as the `flow` of a `[[plugins.grants]]` table spells it, for
    /// the grant `grant` of `plugin`. A built-in provider keeps its table as data and reads it
    /// here, as a bundle's manifest does.
    ///
    /// # Errors
    /// [`ManifestError::FlowData`] or [`ManifestError::BadFlow`] for a table the manifest would
    /// refuse; text that is not TOML of that shape is [`ManifestError::FlowData`] too.
    pub fn from_toml(plugin: &PluginName, grant: &str, text: &str) -> Result<Self, ManifestError> {
        let table: RawFlowTable =
            toml::from_str(text).map_err(|error| ManifestError::FlowData {
                grant: grant.to_owned(),
                why: error.message().to_owned(),
            })?;
        RawFlow::Table(table).declare(plugin, grant)
    }
}

/// A grant's flow: a word for a flow that declares nothing, or a table naming its kind and what
/// it declares.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum RawFlow {
    Word(String),
    Table(RawFlowTable),
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum RawFlowTable {
    AuthCode {
        authorize: String,
        token: String,
        #[serde(rename = "client-id")]
        client_id: String,
        #[serde(rename = "client-secret")]
        client_secret: String,
        #[serde(default)]
        extra: BTreeMap<String, String>,
        parts: Vec<RawPart>,
    },
    JwtBearer {
        token: String,
        scope: String,
    },
    DeviceCode {
        device: String,
        token: String,
        #[serde(rename = "client-id")]
        client_id: String,
        scope: String,
    },
}

/// One part of an authorization-code flow, as the file spells it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawPart {
    name: String,
    sentence: String,
    scopes: Vec<String>,
}

impl RawFlow {
    /// Whether this flow signs in as the client whose id or secret is the credential `name`.
    #[must_use]
    pub fn names_client(&self, name: &str) -> bool {
        match self {
            RawFlow::Word(_)
            | RawFlow::Table(RawFlowTable::JwtBearer { .. } | RawFlowTable::DeviceCode { .. }) => {
                false
            }
            RawFlow::Table(RawFlowTable::AuthCode {
                client_id,
                client_secret,
                ..
            }) => client_id == name || client_secret == name,
        }
    }

    /// The flow of the grant `grant`; an authorization code's client is named in `plugin`'s
    /// namespace.
    ///
    /// # Errors
    /// A [`ManifestError`] the flow's kind refuses it with.
    pub fn declare(self, plugin: &PluginName, grant: &str) -> Result<Flow, ManifestError> {
        match self {
            RawFlow::Word(word) => Flow::parse(&word),
            RawFlow::Table(RawFlowTable::DeviceCode {
                device,
                token,
                client_id,
                scope,
            }) => Ok(Flow::DeviceCode(DeviceCode::declare(
                grant,
                (&device, &token),
                &client_id,
                &scope,
            )?)),
            RawFlow::Table(RawFlowTable::JwtBearer { token, scope }) => {
                Ok(Flow::JwtBearer(JwtBearer::declare(grant, &token, &scope)?))
            }
            RawFlow::Table(RawFlowTable::AuthCode {
                authorize,
                token,
                client_id,
                client_secret,
                extra,
                parts,
            }) => {
                let parts = Parts::declare(
                    grant,
                    parts
                        .iter()
                        .map(|part| (part.name.as_str(), part.sentence.as_str(), &part.scopes[..])),
                )?;
                let raw = RawAuthCode {
                    authorize: &authorize,
                    token: &token,
                    client_id: &client_id,
                    client_secret: &client_secret,
                    parts,
                    extra: extra.into_iter().collect(),
                };
                Ok(Flow::AuthCode(Box::new(AuthCode::declare(
                    plugin, grant, raw,
                )?)))
            }
        }
    }
}
