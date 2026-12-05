//! The send transports: one SMTP submission, which Microsoft and the local Proton Bridge both go
//! through, and the Gmail API.
//!
//! Sending is structurally human-only: this crate is unreachable from `suzatary_secretary::agent`.
//! A message reaches a transport already checked (`Outgoing::new`); each transport says
//! whether a failed send may still have gone.

mod submission;

use std::path::Path;
use std::time::Duration;

use base64::Engine as _;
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

use suzatary_io_access::http::{Http, HttpError, Req, Ureq};
use suzatary_io_access::secrets::Resolves;
use suzatary_io_access::tokens::{Bearer, unix_now};
use suzatary_mail::mail::oauth::Smtp;

use crate::oauth::device_code;

const MICROSOFT_HOST: &str = "smtp.office365.com";
/// The submission port, which takes STARTTLS and not implicit TLS, as Microsoft requires.
const MICROSOFT_PORT: u16 = 587;
/// The box's send grant on Microsoft's server. Its value is still kept in the token store's `smtp`
/// slot, by account, until the Microsoft bundle names it.
const MICROSOFT_GRANT: &str = "PLUGIN_MICROSOFT_SMTP";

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
        let envelope = envelope(out)?;
        let credential = credential()?;
        let Submission::Smtp(smtp) = submission;
        submission::submit(smtp, user, &credential, &envelope, &mime)?;
        Ok(Sent {
            message_id: angle(message_id),
            recipients: out.recipients(),
            bytes_sent: mime.len(),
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

/// Microsoft's submission, on the box's grant to send there.
///
/// # Errors
/// `Transport` at `Credentials` if the declaration does not hold.
pub fn microsoft() -> Result<Submission, SendError> {
    let flow = device_code::<Smtp>(MICROSOFT_GRANT).map_err(|error| SendError::Transport {
        step: Step::Credentials,
        why: format!("the microsoft submission: {error}"),
    })?;
    declared(
        "microsoft",
        MICROSOFT_GRANT,
        Flow::DeviceCode(flow),
        (MICROSOFT_HOST, MICROSOFT_PORT),
        Reach::Public,
        Trust::Roots,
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
    let failed = |why: &dyn std::fmt::Display| SendError::Transport {
        step: Step::Credentials,
        why: format!("the {plugin} submission: {why}"),
    };
    let places = Places::parse(grant, Some(&format!("{host}:{port}")), None, &[])
        .map_err(|error| failed(&error))?;
    let send = ["send".to_owned()];
    let grant = Grant::declare(&PluginName::known(plugin), grant, flow, &send, places)
        .map_err(|error| failed(&error))?;
    let endpoint = Endpoint::new(host, port, reach, trust).map_err(|error| failed(&error))?;
    Submission::smtp(endpoint, Security::Starttls, &grant).map_err(|error| failed(&error))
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

const GMAIL_SEND_URL: &str = "https://gmail.googleapis.com/gmail/v1/users/me/messages/send";

const GMAIL_SEND_TIMEOUT: Duration = Duration::from_mins(1);

impl From<crate::gmail::GrantError> for SendError {
    fn from(failed: crate::gmail::GrantError) -> Self {
        let step = match failed {
            crate::gmail::GrantError::Credentials(_) => Step::Credentials,
            crate::gmail::GrantError::Auth(_) => Step::Auth,
        };
        SendError::Transport {
            step,
            why: failed.why().to_owned(),
        }
    }
}

/// A POST that never left, or a 4xx, did not send; one lost after leaving, or a 5xx, may have.
fn gmail_send_raw(http: &dyn Http, token: &Secret, raw: &str) -> Result<(), SendError> {
    let resp = http
        .send(
            Req::json(GMAIL_SEND_URL, &serde_json::json!({ "raw": raw }))
                .header("Authorization", format!("Bearer {}", token.expose()))
                .timeout(GMAIL_SEND_TIMEOUT),
        )
        .map_err(|error| match error {
            HttpError::NotSent(why) => SendError::Transport {
                step: Step::Connect,
                why,
            },
            private @ HttpError::Private { .. } => SendError::Transport {
                step: Step::Connect,
                why: private.to_string(),
            },
            HttpError::TimedOut(why) | HttpError::Lost(why) => SendError::Unanswered(why),
        })?;
    if !resp.ok() {
        let why = format!(
            "HTTP {}: {}",
            resp.status,
            suzatary_base::spelling::shorten(&resp.text(), crate::gmail::ERROR_CAP)
        );
        return Err(if resp.status < 500 {
            SendError::Transport {
                step: Step::Message,
                why,
            }
        } else {
            SendError::Unanswered(why)
        });
    }
    Ok(())
}

/// Send `out` via the Gmail API, borrowing lieer's grant from `maildir`.
///
/// # Errors
/// `Transport` at `Credentials`, `Auth`, `Connect` or `Message` (a 4xx); `Unanswered` for a POST
/// lost on the way or a 5xx.
pub struct Gmail<'a> {
    /// The account's lieer maildir, which holds its grant.
    pub maildir: &'a Path,
}

impl Transport for Gmail<'_> {
    fn send(&self, out: &Outgoing, message_id: &str, date: i64) -> Result<Sent, SendError> {
        let maildir = self.maildir;

        let mime = build_mime(out, message_id, date)?;
        let creds = crate::gmail::Lieer::read(maildir)?;
        let http = Ureq::new();
        let token = Bearer::new(creds).token(&http, unix_now())?;
        gmail_api(&http, &token, out, message_id, &mime)
    }
}

/// Send `out` via the Gmail API with a `token` the box minted from a Google sign-in.
pub struct GoogleApi<'a> {
    /// An access token holding `gmail.modify`.
    pub token: &'a Secret,
}

impl Transport for GoogleApi<'_> {
    fn send(&self, out: &Outgoing, message_id: &str, date: i64) -> Result<Sent, SendError> {
        let mime = build_mime(out, message_id, date)?;
        gmail_api(&Ureq::new(), self.token, out, message_id, &mime)
    }
}

fn gmail_api(
    http: &dyn Http,
    token: &Secret,
    out: &Outgoing,
    message_id: &str,
    mime: &[u8],
) -> Result<Sent, SendError> {
    // Padded, because Gmail's API documents only the padded url-safe form.
    let raw = base64::engine::general_purpose::URL_SAFE.encode(mime);
    gmail_send_raw(http, token, &raw)?;
    Ok(Sent {
        message_id: angle(message_id),
        recipients: out.recipients(),
        // The posted base64's length, so about 4/3 of the other transports' for one message.
        bytes_sent: raw.len(),
    })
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
        let submission = microsoft().expect("the declaration holds");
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
        assert!(microsoft().is_ok());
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
    fn envelope_builds_from_the_sender_and_to_plus_cc() {
        let out = Outgoing::new(Composed {
            cc: vec!["third@example.test".to_owned()],
            ..composed()
        })
        .expect("a sendable message");
        let built = envelope(&out).expect("a valid outgoing builds");
        assert_eq!(
            built.from().map(std::string::ToString::to_string),
            Some("her@example.test".to_owned())
        );
        let to: Vec<String> = built
            .to()
            .iter()
            .map(std::string::ToString::to_string)
            .collect();
        assert_eq!(
            to,
            vec![
                "him@example.test".to_owned(),
                "third@example.test".to_owned()
            ]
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
