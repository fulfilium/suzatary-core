//! How a bundle's account submits mail, as its manifest's `[submission]` declares it.
//!
//! The table is parsed once into a [`Submitting`]. The grant it names must be declared in the same
//! manifest, must be for sending, and must reach the server or the url the table names, so a
//! `Submitting` that exists has passed the question the host asks again when it sends.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer};

use super::{Allowed, Place, Sends};
use suzatary_health::health::plugin::{CredentialName, ManifestError, PluginUrl, Server};

/// How a connection to a mail server becomes private. The endpoint's trust says which
/// certificate it must present.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Security {
    /// Plain at first, then upgraded by the server's `STARTTLS` (RFC 3207), as on port 587.
    Starttls,
    /// TLS from the first byte, as on port 465.
    Tls,
}

/// How a message becomes the one field of a posted body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Encoding {
    /// Padded base64 over the URL-safe alphabet, which Gmail documents.
    Base64url,
}

/// The `[submission]` table as the file spells it.
///
/// A table the sum does not hold is refused in words that name the key.
#[derive(Debug, Deserialize)]
#[serde(
    remote = "Self",
    tag = "kind",
    rename_all = "kebab-case",
    deny_unknown_fields
)]
pub enum RawSubmission {
    Smtp {
        endpoint: String,
        security: Security,
        grant: String,
    },
    RawPost {
        url: String,
        field: String,
        encoding: Encoding,
        grant: String,
    },
}

impl<'de> Deserialize<'de> for RawSubmission {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Self::deserialize(from).map_err(|why| D::Error::custom(format!("the [submission] {why}")))
    }
}

/// A submission whose grant is declared, for sending, at the place it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Submitting {
    /// One SMTP server.
    Smtp {
        server: Server,
        security: Security,
        grant: CredentialName,
    },
    /// The message, encoded, as `field` of a JSON body posted to `url`.
    RawPost {
        url: PluginUrl,
        field: String,
        encoding: Encoding,
        grant: CredentialName,
    },
}

impl Submitting {
    /// `raw`, held to the grants `allowed` declares.
    ///
    /// # Errors
    /// [`ManifestError::BadSubmission`] or [`ManifestError::EmptySubmissionField`] for a part that
    /// is not one, [`ManifestError::SubmissionGrant`] for a grant `allowed` does not declare, and
    /// [`ManifestError::SubmissionRefused`] for one that is not for sending or does not reach the
    /// place.
    pub(super) fn declare(allowed: &Allowed, raw: RawSubmission) -> Result<Self, ManifestError> {
        match raw {
            RawSubmission::Smtp {
                endpoint,
                security,
                grant,
            } => {
                let server =
                    Server::parse(&endpoint).map_err(|_| ManifestError::BadSubmission {
                        key: "endpoint",
                        text: endpoint,
                        wanted: "host:port",
                    })?;
                let grant = admitted(allowed, &grant, Place::Server(&server))?;
                Ok(Submitting::Smtp {
                    server,
                    security,
                    grant,
                })
            }
            RawSubmission::RawPost {
                url,
                field,
                encoding,
                grant,
            } => {
                let url = PluginUrl::parse(&url).ok_or(ManifestError::BadSubmission {
                    key: "url",
                    text: url,
                    wanted: "an http(s) URL",
                })?;
                if field.is_empty() {
                    return Err(ManifestError::EmptySubmissionField);
                }
                let grant = admitted(allowed, &grant, Place::Url(&url))?;
                Ok(Submitting::RawPost {
                    url,
                    field,
                    encoding,
                    grant,
                })
            }
        }
    }
}

/// The name of the grant `name`, once `allowed` declares it and it admits a send at `place`.
fn admitted(
    allowed: &Allowed,
    name: &str,
    place: Place<'_>,
) -> Result<CredentialName, ManifestError> {
    let grant = allowed
        .granted(name)
        .ok_or_else(|| ManifestError::SubmissionGrant(name.to_owned()))?;
    grant
        .admit::<Sends>(place)
        .map_err(|why| ManifestError::SubmissionRefused(why.to_string()))?;
    Ok(grant.name().clone())
}
