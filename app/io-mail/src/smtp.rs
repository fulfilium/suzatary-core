//! The send transports: one SMTP submission, which Microsoft and the local Proton Bridge both go
//! through, and a raw post, as the Gmail API takes one.
//!
//! Sending is structurally human-only: this crate is unreachable from `suzatary_secretary::agent`.
//! A message reaches a transport already checked (`Outgoing::new`); each transport says
//! whether a failed send may still have gone.

mod raw_post;
mod submission;

use std::path::Path;

use lettre::Address;
use lettre::address::Envelope;
use rustls_pki_types::CertificateDer;
use rustls_pki_types::pem::PemObject as _;
use suzatary_base::capability::Secret;
use suzatary_grant::Flow;
use suzatary_health::health::plugin::PluginName;
use suzatary_mail::mail::send::{Outgoing, SendError, Sent, Step, angle, build_mime};
use suzatary_mail::mail::transport::Transport;
use suzatary_plugin::imap::{Endpoint, Reach, Trust};
use suzatary_plugin::submission::{Security, Submission};
use suzatary_plugin::{Credential, Pin};
use suzatary_services::plugin::{Grant, Places};

use suzatary_io_access::http::Ureq;
use suzatary_io_access::secrets::Resolves;

use crate::tables::{SIGN_IN_WITHIN, Tables};

const BRIDGE_HOST: &str = "127.0.0.1";
const BRIDGE_PORT: u16 = 1025;
/// The box's send grant on the Bridge. Its value is still `PROTON_BRIDGE_PASSWORD`, until the
/// Proton bundle names it.
const BRIDGE_GRANT: &str = "PLUGIN_PROTON_BRIDGE_PASSWORD";

/// A fixed string, because secretspec's audit log is searched for exactly this text.
const BRIDGE_REASON: &str = "suzatary send: proton smtp";

/// Whose address a message may be `From`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Identity {
    /// The account that signs in, in any case: its server refuses another sender.
    Account,
    /// Any address the account holds, so the signing-in user is kept apart from the sender.
    Aliases,
}

/// A [`Transport`] that submits through `submission`, signed in as `user`. The credential picks the
/// AUTH mechanism.
///
/// # Errors
/// `WrongIdentity` or `Refused` before anything is opened; `Transport` at `Credentials` or at the
/// step the server failed; `Unanswered` when the connection failed after the message was handed
/// over.
pub struct Submit<'a> {
    pub submission: &'a Submission,
    pub user: &'a str,
    pub identity: Identity,
    /// What to sign in with, asked for once the message is built and its envelope checked.
    pub credential: &'a dyn Fn() -> Result<Credential, SendError>,
}

impl Transport for Submit<'_> {
    fn send(&self, out: &Outgoing, message_id: &str, date: i64) -> Result<Sent, SendError> {
        let Self {
            submission,
            user,
            identity,
            credential,
        } = *self;
        match identity {
            Identity::Account => same_sender(out, user)?,
            Identity::Aliases => {}
        }
        let mime = build_mime(out, message_id, date)?;
        let bytes_sent = match submission {
            Submission::Smtp(smtp) => {
                let envelope = envelope(out)?;
                let credential = credential()?;
                submission::submit(smtp, user, &credential, &envelope, &mime)?;
                mime.len()
            }
            Submission::RawPost(post) => match credential()? {
                Credential::Bearer(token) => raw_post::submit(post, &Ureq::new(), &token, &mime)?,
                Credential::Password(_) => {
                    return Err(SendError::Transport {
                        step: Step::Credentials,
                        why: "a raw post signs in with a bearer token, and this grant gives a \
                              password"
                            .to_owned(),
                    });
                }
            },
        };
        Ok(Sent {
            message_id: angle(message_id),
            recipients: out.recipients(),
            bytes_sent,
        })
    }
}

/// `WrongIdentity` unless `out` is from `email`, in any case.
fn same_sender(out: &Outgoing, email: &str) -> Result<(), SendError> {
    if out.sender().as_str().eq_ignore_ascii_case(email) {
        Ok(())
    } else {
        Err(SendError::WrongIdentity {
            from: out.sender().to_string(),
            account: email.to_owned(),
        })
    }
}

/// Why `plugin` has no submission to sign in to.
fn undeclared(plugin: &str, why: &dyn std::fmt::Display) -> SendError {
    SendError::Transport {
        step: Step::Credentials,
        why: format!("the {plugin} submission: {why}"),
    }
}

/// The submission the plugin table `plugin` declares.
///
/// # Errors
/// `Transport` at `Credentials` when no table has the name, or it declares no submission.
pub fn plugged(tables: &Tables, plugin: &str) -> Result<Submission, SendError> {
    let table = tables
        .of(plugin)
        .ok_or_else(|| undeclared(plugin, &"no [[plugins]] table has this name"))?;
    Submission::declared(table)
        .map_err(|error| undeclared(plugin, &error))?
        .ok_or_else(|| undeclared(plugin, &"it declares no [submission]"))
}

/// What the grant of a declared `submission` signs in with.
///
/// # Errors
/// `Transport` at `Auth` naming the grant's refusal.
pub fn plugged_credential(
    submission: &Submission,
    tables: &Tables,
) -> Result<Credential, SendError> {
    suzatary_plugin::credential(submission.grant(), tables.effects(), SIGN_IN_WITHIN).map_err(
        |refusal| SendError::Transport {
            step: Step::Auth,
            why: refusal.to_string(),
        },
    )
}

/// The local Proton Bridge's submission, which presents the certificate at `cert`. The Bridge's
/// self-signed certificate is pinned rather than trusted through a root store, because webpki
/// refuses a CA certificate as an end entity.
///
/// # Errors
/// `Transport` at `Credentials` if the certificate cannot be read or the declaration does not hold.
pub fn bridge(cert: &Path) -> Result<Submission, SendError> {
    declared(
        "proton",
        BRIDGE_GRANT,
        Flow::Password,
        (BRIDGE_HOST, BRIDGE_PORT),
        Reach::Loopback,
        Trust::Pinned(Pin::new(read_bridge_certificate(cert)?)),
    )
}

/// A STARTTLS submission to `server`, on a grant of `plugin` to send there.
fn declared(
    plugin: &'static str,
    grant: &str,
    flow: Flow,
    (host, port): (&str, u16),
    reach: Reach,
    trust: Trust,
) -> Result<Submission, SendError> {
    let places = Places::parse(grant, Some(&format!("{host}:{port}")), None, &[])
        .map_err(|error| undeclared(plugin, &error))?;
    let send = ["send".to_owned()];
    let grant = Grant::declare(&PluginName::known(plugin), grant, flow, &send, &[], places)
        .map_err(|error| undeclared(plugin, &error))?;
    let endpoint =
        Endpoint::new(host, port, reach, trust).map_err(|error| undeclared(plugin, &error))?;
    Submission::smtp(endpoint, Security::Starttls, &grant)
        .map_err(|error| undeclared(plugin, &error))
}

/// The Bridge's password.
///
/// # Errors
/// `Transport` at `Credentials` when the secret store cannot answer or holds no value.
pub fn bridge_password(secrets: &dyn Resolves) -> Result<Secret, SendError> {
    secrets
        .get("PROTON_BRIDGE_PASSWORD", BRIDGE_REASON)
        .map_err(|locked| SendError::Transport {
            step: Step::Credentials,
            why: locked.to_string(),
        })?
        .ok_or_else(|| SendError::Transport {
            step: Step::Credentials,
            why: "no PROTON_BRIDGE_PASSWORD in secretspec or the environment".to_owned(),
        })
}

/// The fix names the IMAP port because the Bridge presents the same certificate on both.
fn read_bridge_certificate(path: &Path) -> Result<CertificateDer<'static>, SendError> {
    let failed = |doing: &str, error: &dyn std::fmt::Display| SendError::Transport {
        step: Step::Credentials,
        why: format!(
            "{doing} the pinned Bridge certificate at {}: {error} — re-extract with: \
             openssl s_client -starttls imap -connect 127.0.0.1:1143 </dev/null 2>/dev/null \
             | openssl x509 > {}",
            path.display(),
            path.display()
        ),
    };
    let pem = std::fs::read(path).map_err(|error| failed("reading", &error))?;
    CertificateDer::from_pem_slice(&pem).map_err(|error| failed("parsing", &error))
}

/// The SMTP envelope (`to + cc`, hence no Bcc), refusing an address the RFC 5321 grammar
/// rejects even when [`suzatary_mail::mail::address::EmailAddress`]'s thin check passed it.
fn envelope(out: &Outgoing) -> Result<Envelope, SendError> {
    let parse = |address: &str| -> Result<Address, SendError> {
        address
            .parse::<Address>()
            .map_err(|error| SendError::Refused(format!("not an address: {address} ({error})")))
    };
    let from = parse(out.sender().as_str())?;
    let to = out
        .recipients()
        .iter()
        .map(|address| parse(address))
        .collect::<Result<Vec<Address>, SendError>>()?;
    Envelope::new(Some(from), to).map_err(|error| SendError::Refused(error.to_string()))
}

/// A raw post to Gmail's `messages.send` on Google's one grant, which both transports' tests send
/// through.
#[cfg(test)]
pub(crate) fn gmail_raw_post() -> Submission {
    use suzatary_health::health::plugin::PluginUrl;
    use suzatary_plugin::submission::Encoding;

    const ORIGIN: &str = "https://gmail.googleapis.com";
    const PATH: &str = "/gmail/v1/users/me/messages/";
    const GRANT: &str = "PLUGIN_GOOGLE_GRANT";
    const FLOW: &str = r#"
        kind = "auth-code"
        authorize = "https://auth.example.test/authorize"
        token = "https://auth.example.test/token"
        client-id = "PLUGIN_GOOGLE_CLIENT_ID"
        client-secret = "PLUGIN_GOOGLE_CLIENT_SECRET"
        [[parts]]
        name = "mail"
        sentence = "its mail (read and send)"
        scopes = ["https://auth.example.test/mail"]
    "#;
    let url = PluginUrl::parse(&format!("{ORIGIN}{PATH}send")).expect("a url");
    let places = Places::parse(GRANT, None, Some(ORIGIN), &[PATH.to_owned()]).expect("places");
    let purpose = ["read".to_owned(), "send".to_owned()];
    let google = PluginName::known("google");
    let flow = suzatary_grant::AuthCode::from_toml(&google, GRANT, FLOW).expect("a flow");
    let grant = Grant::declare(
        &google,
        GRANT,
        Flow::AuthCode(Box::new(flow)),
        &purpose,
        &["mail".to_owned()],
        places,
    )
    .expect("a grant");
    Submission::raw_post(url, "raw", Encoding::Base64url, &grant).expect("a raw post")
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use suzatary_mail::mail::send::Composed;

    fn composed() -> Composed {
        Composed {
            sender: "her@example.test".to_owned(),
            to: vec!["him@example.test".to_owned()],
            subject: "Re: the thing".to_owned(),
            body: "One line.\n".to_owned(),
            ..Composed::default()
        }
    }

    // Passes with no network, which proves no connection was attempted and no secret was read.
    #[test]
    fn an_account_identity_is_checked_before_the_secret_or_any_connection() {
        let out = Outgoing::new(Composed {
            sender: "someone-else@example.test".to_owned(),
            ..composed()
        })
        .expect("a sendable message");
        let submission = gmail_raw_post();
        let asked = Cell::new(false);
        let result = Submit {
            submission: &submission,
            user: "her@example.test",
            identity: Identity::Account,
            credential: &|| {
                asked.set(true);
                Ok(Credential::Bearer(Secret::new("unused")))
            },
        }
        .send(&out, "id@x.test", 0);
        assert_eq!(
            result,
            Err(SendError::WrongIdentity {
                from: "someone-else@example.test".to_owned(),
                account: "her@example.test".to_owned(),
            })
        );
        assert!(!asked.get());
    }

    #[test]
    fn the_identity_check_is_case_insensitive() {
        let out = Outgoing::new(Composed {
            sender: "HER@Example.Test".to_owned(),
            ..composed()
        })
        .expect("a sendable message");
        assert_eq!(same_sender(&out, "her@example.test"), Ok(()));
    }

    #[test]
    fn the_boxs_submissions_are_declared_to_hold() {
        let dir = suzatary_testkit::scratch("submissions");
        let cert = dir.path().join("bridge-cert.pem");
        std::fs::write(&cert, include_bytes!("../tests/fixtures/bridge-cert.pem")).expect("a pin");
        assert!(bridge(&cert).is_ok());
        let missing = bridge(&dir.path().join("none.pem")).map(|_| ());
        assert!(
            matches!(
                missing,
                Err(SendError::Transport {
                    step: Step::Credentials,
                    ..
                })
            ),
            "{missing:?}"
        );
    }

    #[test]
    fn an_address_the_transport_would_refuse_is_refused_before_it() {
        assert!(
            Outgoing::new(Composed {
                to: vec!["a<b@example.test".to_owned()],
                ..composed()
            })
            .is_err()
        );
    }
}
