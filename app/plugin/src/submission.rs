//! How an account submits mail for delivery, as it declares it: a [`Submission`] holds the
//! server, the way its connection is secured, and the grant that admitted a send there.
//!
//! [`Submission::smtp`] and [`Submission::raw_post`] are the only doors in. Each asks the grant for
//! a send at its place before anything is resolved or sent, so a grant that is not for sending, or
//! does not reach that server or url, never becomes a submission. The conversation over the
//! connection, or the post, is the caller's.

use std::net::TcpStream;

use suzatary_health::health::plugin::PluginUrl;
use suzatary_services::plugin::{Admitted, Allowed, Grant, Place, Sends, Submitting, Unadmitted};
pub use suzatary_services::plugin::{Encoding, Security};

use crate::imap::{Endpoint, Reach, SessionError, TlsStream, Trust};

/// The ways mail leaves the box. Each variant is one protocol with its own connection and sign-in.
#[derive(Debug)]
pub enum Submission {
    Smtp(Smtp),
    RawPost(RawPost),
}

/// A url the message is posted to as the one field of a JSON body, and the grant admitted to send
/// there.
#[derive(Debug)]
pub struct RawPost {
    url: PluginUrl,
    field: String,
    encoding: Encoding,
    grant: Admitted<Sends>,
}

/// One SMTP server, the way it is secured, and the grant admitted to send to it.
///
/// ```compile_fail
/// use suzatary_plugin::imap::Endpoint;
/// use suzatary_plugin::submission::{Security, Smtp};
/// use suzatary_services::plugin::{Admitted, Reads};
/// fn forged(endpoint: Endpoint, grant: Admitted<Reads>) -> Smtp {
///     Smtp { endpoint, security: Security::Tls, grant }
/// }
/// ```
#[derive(Debug)]
pub struct Smtp {
    endpoint: Endpoint,
    security: Security,
    grant: Admitted<Sends>,
}

impl Submission {
    /// `grant`'s send at `endpoint`.
    ///
    /// # Errors
    /// [`SessionError::Ungranted`] when the grant's purpose leaves out sending, or it does not
    /// reach the endpoint's server. Nothing has been resolved or dialled.
    pub fn smtp(
        endpoint: Endpoint,
        security: Security,
        grant: &Grant,
    ) -> Result<Self, SessionError> {
        let grant = endpoint.granted::<Sends>(grant)?;
        Ok(Submission::Smtp(Smtp {
            endpoint,
            security,
            grant,
        }))
    }

    /// `grant`'s send to `url`.
    ///
    /// # Errors
    /// [`Unadmitted`] when the grant's purpose leaves out sending, or it does not reach the url.
    /// Nothing has been sent.
    pub fn raw_post(
        url: PluginUrl,
        field: &str,
        encoding: Encoding,
        grant: &Grant,
    ) -> Result<Self, Unadmitted> {
        let grant = grant.admit::<Sends>(Place::Url(&url))?;
        Ok(Submission::RawPost(RawPost {
            url,
            field: field.to_owned(),
            encoding,
            grant,
        }))
    }
}

/// Why a declared submission was not made.
#[derive(Debug, thiserror::Error)]
pub enum Undeclared {
    #[error(transparent)]
    Smtp(#[from] SessionError),
    #[error(transparent)]
    RawPost(#[from] Unadmitted),
}

impl Submission {
    /// The submission `allowed` declares, over the public internet and checked against the web's
    /// roots, or `None` when it declares none.
    ///
    /// # Errors
    /// [`Undeclared`] when the endpoint is not a server name or the grant refuses the place, which a
    /// manifest's admission already ruled out.
    pub fn declared(allowed: &Allowed) -> Result<Option<Self>, Undeclared> {
        Ok(match allowed.submission() {
            None => None,
            Some(Submitting::Smtp {
                server,
                security,
                grant,
            }) => {
                let endpoint =
                    Endpoint::new(server.host(), server.port(), Reach::Public, Trust::Roots)?;
                Some(Self::smtp(endpoint, *security, grant)?)
            }
            Some(Submitting::RawPost {
                url,
                field,
                encoding,
                grant,
            }) => Some(Self::raw_post(url.clone(), field, *encoding, grant)?),
        })
    }
}

impl Submission {
    /// The grant that admitted the send.
    #[must_use]
    pub fn grant(&self) -> &Admitted<Sends> {
        match self {
            Submission::Smtp(smtp) => smtp.grant(),
            Submission::RawPost(post) => post.grant(),
        }
    }
}

impl RawPost {
    #[must_use]
    pub fn url(&self) -> &PluginUrl {
        &self.url
    }

    #[must_use]
    pub fn field(&self) -> &str {
        &self.field
    }

    #[must_use]
    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    #[must_use]
    pub fn grant(&self) -> &Admitted<Sends> {
        &self.grant
    }
}

impl Smtp {
    #[must_use]
    pub fn security(&self) -> Security {
        self.security
    }

    #[must_use]
    pub fn grant(&self) -> &Admitted<Sends> {
        &self.grant
    }

    /// Resolve, refuse an address outside the declared reach, and connect, with no TLS yet.
    pub fn dial(&self) -> Result<TcpStream, SessionError> {
        self.endpoint.dial()
    }

    /// The handshake over `tcp` against the declared trust.
    pub fn secure(&self, tcp: TcpStream) -> Result<TlsStream, SessionError> {
        self.endpoint.secure(tcp)
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use suzatary_grant::Flow;
    use suzatary_health::health::plugin::PluginName;
    use suzatary_services::plugin::Places;

    use super::*;
    use crate::imap::{Reach, Trust};

    fn grant(purpose: &[&str], server: &str) -> Grant {
        let purpose: Vec<String> = purpose.iter().map(|word| (*word).to_owned()).collect();
        let places = Places::parse("G", Some(server), None, &[]).expect("places");
        Grant::declare(
            &PluginName::known("mail"),
            "PLUGIN_MAIL_G",
            Flow::Password,
            &purpose,
            &[],
            places,
        )
        .expect("a grant")
    }

    fn here() -> (TcpListener, String, Endpoint) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a local port");
        let port = listener.local_addr().expect("its address").port();
        listener.set_nonblocking(true).expect("non-blocking");
        let endpoint =
            Endpoint::new("127.0.0.1", port, Reach::Loopback, Trust::Roots).expect("an endpoint");
        (listener, format!("127.0.0.1:{port}"), endpoint)
    }

    /// A security boundary: a read grant is never a way to send, and a send grant reaches only
    /// the server it names. Both are refused before the name is resolved, so the server sees no
    /// connection.
    #[test]
    fn only_a_grant_for_sending_at_this_server_makes_a_submission() {
        let (listener, at, endpoint) = here();
        let refused = |grant: &Grant| {
            Submission::smtp(endpoint.clone(), Security::Starttls, grant)
                .expect_err("refused")
                .to_string()
        };
        assert!(refused(&grant(&["read"], &at)).contains("not granted to send"));
        assert!(refused(&grant(&["send"], "127.0.0.1:1")).contains("does not reach"));
        assert!(listener.accept().is_err(), "nothing connected");

        for purpose in [&["send"][..], &["read", "send"]] {
            let made = Submission::smtp(endpoint.clone(), Security::Starttls, &grant(purpose, &at));
            assert!(matches!(made, Ok(Submission::Smtp(_))), "{purpose:?}");
        }
    }
}
