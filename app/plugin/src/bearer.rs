//! The token a grant signs in for, which a `fetch` that names the grant carries as `Authorization`
//! and a mail server's door sends by `XOAUTH2`.
//!
//! The grant's own value is read here, by name, and never leaves this module but as a token the
//! host sends only to a place the grant reaches, or as the rotated value written back under the
//! grant's own name. Each flow is one request to the token endpoint the bundle declares.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use suzatary_base::capability::Secret;
use suzatary_grant::{
    AuthCode, Client, ClientId, ClientSecret, Flow, JwtBearer, KeptGrant, RefreshToken, Refreshed,
    ServiceKey,
};
use suzatary_health::health::plugin::{CredentialName, Refusal, Said};
use suzatary_io_access::http::Req;
use suzatary_mail::mail::oauth::{Answered, FormPost, OauthError};
use suzatary_services::plugin::{Admitted, Use};

use crate::run::unanswered;
use crate::{Credential, Effects, Rotated, Wall};

/// The most bytes a token endpoint's answer is read to.
const MAX_ANSWER: u64 = 64 * 1024;

/// What a grant's stored value holds besides a refresh token, so a rotated one is written back
/// in the same shape.
enum Stored {
    RefreshToken,
    Grant(KeptGrant),
    /// A service account's key, which no answer replaces.
    ServiceKey,
}

/// What `grant` signs in to a mail server with, within `left` of time: a password as it is
/// stored, and for every flow with a token endpoint a bearer minted there. A rotated refresh token
/// is written back under the grant's name; a failed sign-in writes nothing.
///
/// # Errors
/// A credential refusal for a value or a client the store does not give,
/// [`Refusal::SignInNeeded`] for a sign-in only the owner can make again,
/// [`Refusal::SignInFailed`] for any other value or answer the flow cannot use, and
/// [`Refusal::CredentialUnavailable`] when the store does not take a rotated value.
pub fn credential<U: Use>(
    grant: &Admitted<U>,
    effects: &Effects,
    left: Duration,
) -> Result<Credential, Refusal> {
    match grant.flow() {
        Flow::Password => value(grant.name(), grant.name(), effects).map(Credential::Password),
        Flow::DeviceCode(_) | Flow::AuthCode(_) | Flow::JwtBearer(_) => {
            mint(grant, effects, left).map(Credential::Bearer)
        }
    }
}

/// Sign in with `grant` and answer the access token, within `left` of time. When the answer
/// carries a new refresh token, it is written back under the grant's name before the token is
/// answered; a refused or failed sign-in writes nothing.
///
/// # Errors
/// [`Refusal::GrantNoBearer`] for a flow with no token endpoint, a credential refusal for a value
/// or a client the store does not give, [`Refusal::SignInNeeded`] for a sign-in only the owner can
/// make again, [`Refusal::SignInFailed`] for any other value or answer the flow cannot use, and
/// [`Refusal::CredentialUnavailable`] when the store does not take a rotated value.
pub(crate) fn mint<U: Use>(
    grant: &Admitted<U>,
    effects: &Effects,
    left: Duration,
) -> Result<Secret, Refusal> {
    let name = grant.name();
    let fetched = || value(name, name, effects);
    let failed = |why: String| Refusal::SignInFailed {
        grant: name.clone(),
        why: Said::clip(why),
    };
    let (post, stored) = match grant.flow() {
        Flow::Password => return Err(Refusal::GrantNoBearer(name.clone())),
        Flow::DeviceCode(flow) => {
            let value = fetched()?;
            let refresh = RefreshToken::parse(value.expose())
                .ok_or_else(|| Refusal::SignInNeeded(name.clone()))?;
            (flow.refresh(&refresh), Stored::RefreshToken)
        }
        Flow::AuthCode(flow) => {
            let value = fetched()?;
            let kept = KeptGrant::parse(value.expose(), flow.parts())
                .ok_or_else(|| Refusal::SignInNeeded(name.clone()))?;
            let lacks: Vec<&str> = (grant.needs().parts().iter())
                .filter(|part| !kept.parts.contains(part))
                .map(String::as_str)
                .collect();
            if !lacks.is_empty() {
                return Err(Refusal::GrantLacksParts {
                    grant: name.clone(),
                    parts: lacks.join(","),
                });
            }
            let post = flow.refresh(&client(flow, name, effects)?, &kept.refresh, grant.needs());
            (post, Stored::Grant(kept))
        }
        Flow::JwtBearer(flow) => {
            let value = fetched()?;
            let post = flow.request(&assertion(flow, &value, effects.wall).map_err(&failed)?);
            (post, Stored::ServiceKey)
        }
    };
    let answered = answer(effects, &post, left)?;
    let read = Refreshed::read(&answered).map_err(|refused| match refused {
        OauthError::AdminApproval { code, description } => Refusal::NeedsAdministrator {
            grant: name.clone(),
            code: Said::clip(code),
            description: Said::clip(description),
        },
        other @ (OauthError::Unreadable { .. }
        | OauthError::Refused { .. }
        | OauthError::Unmet { .. }) => failed(other.to_string()),
    });
    match read? {
        Refreshed::Token(access) => Ok(access.token),
        Refreshed::Rotated(access, refresh) => {
            let rotated = match stored {
                Stored::RefreshToken => refresh.secret().clone(),
                Stored::Grant(kept) => KeptGrant { refresh, ..kept }.print(),
                Stored::ServiceKey => return Ok(access.token),
            };
            effects
                .secrets
                .keep(Rotated::new(name.clone(), rotated))
                .map_err(|_| Refusal::CredentialUnavailable(name.clone()))?;
            Ok(access.token)
        }
        // A service account's key is no sign-in the owner can make again.
        Refreshed::Lapsed { lapse, description } => Err(match stored {
            Stored::RefreshToken | Stored::Grant(_) if lapse.ends_sign_in() => {
                Refusal::SignInNeeded(name.clone())
            }
            Stored::RefreshToken | Stored::Grant(_) | Stored::ServiceKey => {
                failed(format!("{lapse}: {description}"))
            }
        }),
    }
}

/// The value the store holds under `what`, asked for the sign-in of `grant`; refused when it is
/// unset or empty.
fn value(
    what: &CredentialName,
    grant: &CredentialName,
    effects: &Effects,
) -> Result<Secret, Refusal> {
    effects
        .secrets
        .get(what.as_str(), &format!("{grant}: the sign-in of a grant"))
        .map_err(|_| Refusal::CredentialUnavailable(what.clone()))?
        .filter(|value| !value.expose().is_empty())
        .ok_or_else(|| Refusal::CredentialUnset(what.clone()))
}

/// The client `flow` signs in as, as the store holds its two names for the sign-in of `grant`.
pub(crate) fn client(
    flow: &AuthCode,
    grant: &CredentialName,
    effects: &Effects,
) -> Result<Client, Refusal> {
    let (id, secret) = flow.client();
    let unusable = |name: &CredentialName| Refusal::SignInFailed {
        grant: name.clone(),
        why: Said::clip("a client of this shape is not one the box signs in as"),
    };
    Ok(Client {
        id: ClientId::parse(value(id, grant, effects)?.expose()).ok_or_else(|| unusable(id))?,
        secret: ClientSecret::parse(value(secret, grant, effects)?.expose())
            .ok_or_else(|| unusable(secret))?,
    })
}

/// The RS256 assertion of the service account `value` holds.
fn assertion(flow: &JwtBearer, value: &Secret, wall: Wall) -> Result<String, String> {
    let key = ServiceKey::parse(value.expose())
        .ok_or("its value is not a service account's key".to_owned())?;
    let signer = jsonwebtoken::EncodingKey::from_rsa_pem(key.private_key.expose().as_bytes())
        .map_err(|error| format!("its key does not sign: {error}"))?;
    jsonwebtoken::encode(
        &jsonwebtoken::Header::new(jsonwebtoken::Algorithm::RS256),
        &flow.claims(&key, seconds(wall)),
        &signer,
    )
    .map_err(|error| format!("its key does not sign: {error}"))
}

/// Seconds since the Unix epoch on the clock `wall` names.
fn seconds(wall: Wall) -> i64 {
    let since_epoch = match wall {
        Wall::System => SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default(),
        Wall::At(since_epoch) => since_epoch,
    };
    i64::try_from(since_epoch.as_secs()).unwrap_or(i64::MAX)
}

/// One token request, answered as the provider's JSON.
pub(crate) fn answer(
    effects: &Effects,
    post: &FormPost,
    left: Duration,
) -> Result<Answered, Refusal> {
    let fields: Vec<(&str, &str)> = post
        .form
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    let sent = effects
        .http
        .send(
            Req::form(&post.url, &fields)
                .timeout(left)
                .limit(MAX_ANSWER),
        )
        .map_err(|failed| unanswered(&failed))?;
    Ok(Answered {
        status: sent.status,
        body: serde_json::from_slice(&sent.body).unwrap_or(serde_json::Value::Null),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex, PoisonError};

    use suzatary_health::health::plugin::PluginName;
    use suzatary_health::health::plugin::PluginUrl;
    use suzatary_io_access::http::{Resp, Scripted};
    use suzatary_io_access::secrets::{Resolves, SecretError};
    use suzatary_services::plugin::{Grant, Place, Places, Reads};

    use super::*;
    use crate::Keeps;

    const AUTH_CODE: &str = r#"
        kind = "auth-code"
        authorize = "https://auth.example.test/authorize"
        token = "https://auth.example.test/token"
        client-id = "PLUGIN_BANK_CLIENT_ID"
        client-secret = "PLUGIN_BANK_CLIENT_SECRET"
        [[parts]]
        name = "statements"
        sentence = "its statements"
        scopes = ["https://api.example.test/statements"]
        [[parts]]
        name = "payments"
        sentence = "its payments"
        scopes = ["https://api.example.test/payments"]
    "#;

    const JWT_BEARER: &str = r#"
        kind = "jwt-bearer"
        token = "https://auth.example.test/token"
        scope = "https://api.example.test/statements"
    "#;

    const DEVICE_CODE: &str = r#"
        kind = "device-code"
        token = "https://login.example.test/token"
        device = "https://login.example.test/devicecode"
        client-id = "client-1"
        scope = "api offline_access"
    "#;

    struct Store(Mutex<BTreeMap<String, String>>);

    impl Resolves for Store {
        fn get(&self, name: &str, _: &str) -> Result<Option<Secret>, SecretError> {
            let held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            Ok(held.get(name).map(Secret::new))
        }
    }

    impl Keeps for Store {
        fn keep(&self, rotated: Rotated) -> Result<(), SecretError> {
            let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            held.insert(
                rotated.name().to_string(),
                rotated.value().expose().to_owned(),
            );
            Ok(())
        }
    }

    fn grant(table: &str) -> Admitted<Reads> {
        let plugin = PluginName::known("bank");
        let flow = Flow::from_toml(&plugin, "PLUGIN_BANK_GRANT", table).expect("a flow");
        let places = Places::parse(
            "PLUGIN_BANK_GRANT",
            None,
            Some("https://api.example.test"),
            &["/v1/".to_owned()],
        )
        .expect("places");
        let url = PluginUrl::parse("https://api.example.test/v1/statements").expect("a url");
        let parts = match flow {
            Flow::AuthCode(_) => vec!["statements".to_owned()],
            Flow::Password | Flow::DeviceCode(_) | Flow::JwtBearer(_) => Vec::new(),
        };
        Grant::declare(
            &plugin,
            "PLUGIN_BANK_GRANT",
            flow,
            &["read".to_owned()],
            &parts,
            places,
        )
        .expect("a grant")
        .admit::<Reads>(Place::Url(&url))
        .expect("admitted")
    }

    fn effects(http: &Arc<Scripted>, held: &[(&'static str, &str)]) -> Effects {
        Effects {
            http: Arc::clone(http) as _,
            secrets: Arc::new(Store(Mutex::new(
                held.iter()
                    .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                    .collect(),
            ))),
            wall: Wall::At(Duration::from_hours(500_000)),
        }
    }

    fn answering(status: u16, body: &serde_json::Value) -> Arc<Scripted> {
        Arc::new(Scripted::always(Ok(Resp::new(status, body.to_string()))))
    }

    fn field(req: &Req, name: &str) -> String {
        let body = String::from_utf8_lossy(&req.body).into_owned();
        body.split('&')
            .find_map(|pair| pair.strip_prefix(&format!("{name}=")))
            .unwrap_or_default()
            .to_owned()
    }

    /// A throwaway RSA key, as PEM private and public.
    fn keypair() -> (String, String) {
        use rsa::pkcs1::EncodeRsaPublicKey as _;
        use rsa::pkcs8::EncodePrivateKey as _;
        let private = rsa::RsaPrivateKey::new(&mut rand::thread_rng(), 1024).expect("a key");
        let pem = private
            .to_pkcs8_pem(rsa::pkcs8::LineEnding::LF)
            .expect("a PEM");
        let public = private
            .to_public_key()
            .to_pkcs1_pem(rsa::pkcs8::LineEnding::LF)
            .expect("a PEM");
        (pem.to_string(), public)
    }

    const CODE_HELD: [(&str, &str); 3] = [
        ("PLUGIN_BANK_GRANT", "statements,payments 1//refresh"),
        ("PLUGIN_BANK_CLIENT_ID", "client-1"),
        ("PLUGIN_BANK_CLIENT_SECRET", "client-secret-1"),
    ];

    /// A refresh flow against a scripted token endpoint: the grant's value and the declared
    /// client go to the declared endpoint and nowhere else, and the access token that comes back
    /// is the bearer. Authorization code sends its client's secret and asks for only the parts its
    /// use needs, though the grant holds more; device code sends its scope.
    #[test]
    fn a_refresh_flow_trades_its_refresh_token_for_a_bearer() {
        for (table, held, minted, url, fields) in [
            (
                AUTH_CODE,
                &CODE_HELD[..],
                "ya29.minted",
                "https://auth.example.test/token",
                vec![
                    ("grant_type", "refresh_token"),
                    ("refresh_token", "1%2F%2Frefresh"),
                    ("client_id", "client-1"),
                    ("client_secret", "client-secret-1"),
                    ("scope", "https%3A%2F%2Fapi.example.test%2Fstatements"),
                ],
            ),
            (
                DEVICE_CODE,
                &[("PLUGIN_BANK_GRANT", "0.AAA-refresh")][..],
                "EwB.minted",
                "https://login.example.test/token",
                vec![
                    ("grant_type", "refresh_token"),
                    ("client_id", "client-1"),
                    ("refresh_token", "0.AAA-refresh"),
                    ("scope", "api%20offline_access"),
                ],
            ),
        ] {
            let http = answering(
                200,
                &serde_json::json!({"access_token": minted, "expires_in": 3600}),
            );
            let token = mint(&grant(table), &effects(&http, held), Duration::from_secs(5))
                .expect("a bearer");
            assert_eq!(token.expose(), minted);
            let sent = http.sent();
            assert_eq!(sent.len(), 1);
            assert_eq!(sent[0].url, url);
            for (name, value) in fields {
                assert_eq!(field(&sent[0], name), value, "{name}");
            }
        }
    }

    /// A grant the provider ended, and a value that is no grant, need the sign-in again; an outage
    /// and an ended client do not, and a client the store lacks asks nothing.
    #[test]
    fn a_grant_that_cannot_sign_in_says_why_and_asks_no_one_it_must_not() {
        let said = |http: &Arc<Scripted>, held: &[(&'static str, &str)]| {
            mint(
                &grant(AUTH_CODE),
                &effects(http, held),
                Duration::from_secs(5),
            )
            .expect_err("refused")
        };
        let lapsed = answering(
            400,
            &serde_json::json!({"error": "invalid_grant", "error_description": "revoked"}),
        );
        assert!(matches!(
            said(&lapsed, &CODE_HELD),
            Refusal::SignInNeeded(_)
        ));
        let outage = answering(503, &serde_json::json!({}));
        assert!(matches!(
            said(&outage, &CODE_HELD),
            Refusal::SignInFailed { .. }
        ));
        let deleted = answering(401, &serde_json::json!({"error": "invalid_client"}));
        assert!(matches!(
            said(&deleted, &CODE_HELD),
            Refusal::SignInFailed { .. }
        ));
        let silent = answering(200, &serde_json::json!({}));
        let unreadable = [
            ("PLUGIN_BANK_GRANT", "not a grant line"),
            ("PLUGIN_BANK_CLIENT_ID", "client-1"),
            ("PLUGIN_BANK_CLIENT_SECRET", "s"),
        ];
        assert!(matches!(
            said(&silent, &unreadable),
            Refusal::SignInNeeded(_)
        ));
        assert!(
            matches!(said(&silent, &CODE_HELD[1..]), Refusal::CredentialUnset(name) if name.as_str() == "PLUGIN_BANK_GRANT")
        );
        assert!(
            matches!(said(&silent, &CODE_HELD[..2]), Refusal::CredentialUnset(name) if name.as_str() == "PLUGIN_BANK_CLIENT_SECRET")
        );
        let lacking = [
            ("PLUGIN_BANK_GRANT", "payments 1//refresh"),
            CODE_HELD[1],
            CODE_HELD[2],
        ];
        assert!(
            matches!(said(&silent, &lacking), Refusal::GrantLacksParts { parts, .. } if parts == "statements")
        );
        assert!(silent.sent().is_empty());
    }

    /// A device-code grant the provider ended, or whose value is no refresh token, needs the
    /// sign-in again; an outage says its status, and no value at all asks no one.
    #[test]
    fn a_device_code_grant_that_cannot_sign_in_says_why_and_asks_no_one_it_must_not() {
        let said = |http: &Arc<Scripted>, value: &str| {
            let held = [("PLUGIN_BANK_GRANT", value)];
            mint(
                &grant(DEVICE_CODE),
                &effects(http, &held),
                Duration::from_secs(5),
            )
            .expect_err("refused")
        };
        let lapsed = answering(
            400,
            &serde_json::json!({"error": "invalid_grant", "error_description": "expired"}),
        );
        assert!(matches!(said(&lapsed, "0.AAA"), Refusal::SignInNeeded(_)));
        let outage = answering(503, &serde_json::json!({}));
        assert!(
            matches!(said(&outage, "0.AAA"), Refusal::SignInFailed { why, .. } if why.to_string() == "HTTP 503: ")
        );
        let silent = answering(200, &serde_json::json!({}));
        assert!(matches!(
            said(&silent, "not a token"),
            Refusal::SignInNeeded(_)
        ));
        assert!(matches!(said(&silent, ""), Refusal::CredentialUnset(_)));
        assert!(silent.sent().is_empty());
    }

    /// What the store holds under the grant's name.
    fn held(effects: &Effects) -> String {
        effects
            .secrets
            .get("PLUGIN_BANK_GRANT", "the law")
            .expect("the store answers")
            .map(|value| value.expose().to_owned())
            .unwrap_or_default()
    }

    fn answers(bodies: &[serde_json::Value]) -> Arc<Scripted> {
        Arc::new(Scripted::answering(
            bodies
                .iter()
                .map(|body| Ok(Resp::new(200, body.to_string())))
                .collect(),
        ))
    }

    /// A rotated refresh token is written under the grant's own name and is what the next mint
    /// sends; an answer without one leaves the stored value as it was.
    #[test]
    fn a_rotated_refresh_token_is_kept_and_sent_next() {
        let http = answers(&[
            serde_json::json!({"access_token": "EwB.one", "refresh_token": "0.AAB-rotated"}),
            serde_json::json!({"access_token": "EwB.two"}),
        ]);
        let effects = effects(&http, &[("PLUGIN_BANK_GRANT", "0.AAA-refresh")]);
        let grant = grant(DEVICE_CODE);
        let minted = || mint(&grant, &effects, Duration::from_secs(5)).expect("a bearer");
        assert_eq!(minted().expose(), "EwB.one");
        assert_eq!(held(&effects), "0.AAB-rotated");
        assert_eq!(minted().expose(), "EwB.two");
        assert_eq!(held(&effects), "0.AAB-rotated");
        let sent: Vec<String> = http
            .sent()
            .iter()
            .map(|req| field(req, "refresh_token"))
            .collect();
        assert_eq!(sent, ["0.AAA-refresh", "0.AAB-rotated"]);
    }

    /// Each flow writes a rotation back in the shape it stores: an authorization-code grant keeps
    /// every part it holds, those this use did not ask for too, and a service account's key is
    /// never replaced.
    #[test]
    fn a_rotation_is_kept_in_the_shape_its_flow_stores() {
        let rotating = || {
            answering(
                200,
                &serde_json::json!({"access_token": "a", "refresh_token": "1//rotated"}),
            )
        };
        let code = effects(&rotating(), &CODE_HELD);
        mint(&grant(AUTH_CODE), &code, Duration::from_secs(5)).expect("a bearer");
        assert_eq!(held(&code), "statements,payments 1//rotated");

        let (private, _) = keypair();
        let key = serde_json::json!({"client_email": "bot@example.test", "project_id": "p", "private_key": private})
            .to_string();
        let service = effects(&rotating(), &[("PLUGIN_BANK_GRANT", key.as_str())]);
        mint(&grant(JWT_BEARER), &service, Duration::from_secs(5)).expect("a bearer");
        assert_eq!(held(&service), key);
    }

    /// A sign-in that fails writes nothing, whatever the answer carries: an outage, a lapse, and
    /// a refresh token the store could not keep.
    #[test]
    fn a_failed_mint_writes_nothing() {
        for (status, body) in [
            (503, serde_json::json!({"refresh_token": "0.AAB"})),
            (
                400,
                serde_json::json!({"error": "invalid_grant", "refresh_token": "0.AAB"}),
            ),
            (
                200,
                serde_json::json!({"access_token": "a", "refresh_token": "two words"}),
            ),
        ] {
            let effects = effects(&answering(status, &body), &[("PLUGIN_BANK_GRANT", "0.AAA")]);
            let refused = mint(&grant(DEVICE_CODE), &effects, Duration::from_secs(5));
            assert!(
                matches!(
                    refused,
                    Err(Refusal::SignInFailed { .. } | Refusal::SignInNeeded(_))
                ),
                "{body}"
            );
            assert_eq!(held(&effects), "0.AAA", "{body}");
        }
    }

    /// The IMAP door of a device-code grant signs in with the bearer the host mints, never with
    /// the stored refresh token: the scripted server takes no other bearer.
    #[test]
    fn the_imap_door_of_a_device_code_grant_signs_in_with_the_minted_bearer() {
        use crate::imap::scripted::{Log, Scripted as Imap};
        use crate::imap::{Endpoint, Reach, Session, Trust};

        let plugin = PluginName::known("bank");
        let flow = Flow::from_toml(&plugin, "PLUGIN_BANK_GRANT", DEVICE_CODE).expect("a flow");
        let places = Places::parse(
            "PLUGIN_BANK_GRANT",
            Some("imap.example.test:993"),
            None,
            &[],
        )
        .expect("places");
        let grant = Grant::declare(
            &plugin,
            "PLUGIN_BANK_GRANT",
            flow,
            &["read".to_owned()],
            &[],
            places,
        )
        .expect("a grant");
        let http = answering(
            200,
            &serde_json::json!({"access_token": "EwB.minted", "refresh_token": "0.AAB-rotated"}),
        );
        let effects = effects(&http, &[("PLUGIN_BANK_GRANT", "0.AAA-refresh")]);
        let endpoint = Endpoint::new("imap.example.test", 993, Reach::Public, Trust::Roots)
            .expect("an endpoint");
        let log = Log::default();
        let connected = Imap::new(log.clone(), Vec::new())
            .accepting("EwB.minted")
            .connected(&endpoint, &grant)
            .expect("a read grant");
        Session::sign_in(connected, "ada@example.test", |admitted| {
            credential(admitted, &effects, Duration::from_secs(5))
        })
        .expect("a sign-in");
        assert_eq!(
            log.lock().expect("the log").clone(),
            ["AUTHENTICATE XOAUTH2", "XOAUTH2 user=ada@example.test"]
        );
        assert_eq!(field(&http.sent()[0], "refresh_token"), "0.AAA-refresh");
        assert_eq!(held(&effects), "0.AAB-rotated");
    }

    /// The JWT-bearer flow against a scripted token endpoint: the assertion is signed with the
    /// service account's key, carries the five claims for the declared endpoint and scope, and is
    /// the only thing the endpoint is sent.
    #[test]
    fn a_service_account_signs_an_assertion_and_trades_it_for_a_bearer() {
        let (private, public) = keypair();
        let key = serde_json::json!({
            "client_email": "bot@project.example.test",
            "project_id": "p",
            "private_key": private,
        })
        .to_string();
        let http = answering(
            200,
            &serde_json::json!({"access_token": "ya29.service", "expires_in": 3600}),
        );
        let held = [("PLUGIN_BANK_GRANT", key.as_str())];
        let token = mint(
            &grant(JWT_BEARER),
            &effects(&http, &held),
            Duration::from_secs(5),
        )
        .expect("a bearer");
        assert_eq!(token.expose(), "ya29.service");
        let sent = http.sent();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].url, "https://auth.example.test/token");
        assert_eq!(
            field(&sent[0], "grant_type"),
            "urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer"
        );
        let public =
            jsonwebtoken::DecodingKey::from_rsa_pem(public.as_bytes()).expect("a public key");
        let mut check = jsonwebtoken::Validation::new(jsonwebtoken::Algorithm::RS256);
        check.validate_exp = false;
        check.validate_aud = false;
        check.required_spec_claims.clear();
        let decoded = jsonwebtoken::decode::<suzatary_grant::Claims>(
            &field(&sent[0], "assertion"),
            &public,
            &check,
        )
        .expect("the signature verifies");
        assert_eq!(
            decoded.claims,
            suzatary_grant::Claims {
                iss: "bot@project.example.test".to_owned(),
                scope: "https://api.example.test/statements".to_owned(),
                aud: "https://auth.example.test/token".to_owned(),
                iat: 1_800_000_000,
                exp: 1_800_003_600,
            }
        );
    }

    /// A flow that gives no bearer, and a service account that is no key, send nothing.
    #[test]
    fn a_grant_with_no_bearer_or_no_key_sends_nothing() {
        let http = answering(200, &serde_json::json!({}));
        let plugin = PluginName::known("bank");
        let places = Places::parse(
            "PLUGIN_BANK_PASSWORD",
            None,
            Some("https://api.example.test"),
            &["/v1/".to_owned()],
        )
        .expect("places");
        let url = PluginUrl::parse("https://api.example.test/v1/x").expect("a url");
        let password = Grant::declare(
            &plugin,
            "PLUGIN_BANK_PASSWORD",
            Flow::Password,
            &["read".to_owned()],
            &[],
            places,
        )
        .expect("a grant")
        .admit::<Reads>(Place::Url(&url))
        .expect("admitted");
        assert_eq!(
            mint(&password, &effects(&http, &[]), Duration::from_secs(5)).map(|_| ()),
            Err(Refusal::GrantNoBearer(password.name().clone()))
        );
        let held = [("PLUGIN_BANK_GRANT", "a password, not a key")];
        assert!(matches!(
            mint(
                &grant(JWT_BEARER),
                &effects(&http, &held),
                Duration::from_secs(5)
            ),
            Err(Refusal::SignInFailed { .. })
        ));
        assert!(http.sent().is_empty());
    }
}
