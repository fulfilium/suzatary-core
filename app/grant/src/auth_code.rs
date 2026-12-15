//! The authorization-code flow with PKCE (RFC 6749 §4.1, RFC 7636, the practices of RFC 9700), as
//! a bundle declares it and as a sans-I/O state machine: each request a value, each answer read
//! into a parsed one.
//!
//! A provider that grants through no device-code flow sends the owner's browser back to the
//! app's own origin. The rules, each a type:
//!
//! 1. A request is bound to its [`State`] and its PKCE [`Verifier`], both drawn per consent, and
//!    the verifier is sent only to the token endpoint, as its S256 [`Challenge`] beforehand; a
//!    callback's state is compared with the one the box drew, and a code is exchanged at most
//!    once, since the box drops the state as it reads it.
//! 2. The redirect URI is derived from the app's URL, never typed.
//! 3. A grant is read into a [`RefreshToken`], the parts the provider says it granted and the
//!    account its ID token names, which must be the account asked for.

use std::collections::BTreeSet;

use base64::Engine as _;
use suzatary_health::health::plugin::{CredentialName, ManifestError, PluginName};
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::oauth::{Answered, FormPost, OauthError};

use suzatary_health::health::plugin::PluginUrl;

use crate::declared::endpoint;
use crate::tokens::refusal;
use crate::{
    Challenge, Client, ClientId, Code, Flow, Needs, Parts, RefreshToken, State, UnknownPart,
    Verifier,
};

/// Parameters of the consent URL that the flow itself sets, so a declaration cannot.
const RESERVED: [&str; 8] = [
    "client_id",
    "redirect_uri",
    "response_type",
    "scope",
    "state",
    "code_challenge",
    "code_challenge_method",
    "login_hint",
];

/// An authorization-code flow, as a grant declares it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthCode {
    authorize: PluginUrl,
    token: PluginUrl,
    client_id: CredentialName,
    client_secret: CredentialName,
    parts: Parts,
    extra: Vec<(String, String)>,
}

/// What a grant's table says of its flow, before the host checks it.
#[derive(Debug)]
pub(crate) struct RawAuthCode<'a> {
    pub(crate) authorize: &'a str,
    pub(crate) token: &'a str,
    pub(crate) client_id: &'a str,
    pub(crate) client_secret: &'a str,
    pub(crate) parts: Parts,
    pub(crate) extra: Vec<(String, String)>,
}

/// A grant, read: what to keep, which parts the provider says it granted, and the account it was
/// given for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exchanged {
    pub refresh: RefreshToken,
    /// The parts it holds, which may be fewer than were asked for.
    pub granted: BTreeSet<String>,
    /// The account its ID token names.
    pub account: EmailAddress,
}

impl AuthCode {
    /// The flow of the grant `grant`, whose client is named in `plugin`'s namespace: the
    /// bundle's, since every table of a bundle signs in as one client.
    ///
    /// # Errors
    /// [`ManifestError::FlowData`] for an endpoint that is not https or loopback, an extra
    /// parameter the flow sets itself or that is not a name and a value of printable text; the
    /// error of a client name outside the plugin's namespace.
    pub(crate) fn declare(
        plugin: &PluginName,
        grant: &str,
        raw: RawAuthCode<'_>,
    ) -> Result<Self, ManifestError> {
        let refused = |why: String| ManifestError::FlowData {
            grant: grant.to_owned(),
            why,
        };
        for (name, value) in &raw.extra {
            let named = !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte == b'_');
            let plain = value.bytes().all(|byte| byte.is_ascii_graphic());
            if !named || !plain || RESERVED.contains(&name.as_str()) {
                return Err(refused(format!(
                    "{name:?} is not a parameter a flow may add"
                )));
            }
        }
        let (authorize, token) = (
            endpoint(raw.authorize).map_err(&refused)?,
            endpoint(raw.token).map_err(&refused)?,
        );
        Ok(Self {
            authorize,
            token,
            client_id: CredentialName::parse(plugin, raw.client_id)?,
            client_secret: CredentialName::parse(plugin, raw.client_secret)?,
            parts: raw.parts,
            extra: raw.extra,
        })
    }

    /// The flow a table declares, as [`Flow::from_toml`] reads it, for a provider the box keeps
    /// as data.
    ///
    /// # Errors
    /// The table's [`ManifestError`], or [`ManifestError::FlowData`] for one of another kind.
    pub fn from_toml(plugin: &PluginName, grant: &str, text: &str) -> Result<Self, ManifestError> {
        match Flow::from_toml(plugin, grant, text)? {
            Flow::AuthCode(code) => Ok(*code),
            Flow::Password | Flow::DeviceCode(_) | Flow::JwtBearer(_) => {
                Err(ManifestError::FlowData {
                    grant: grant.to_owned(),
                    why: "it is not an authorization-code flow".to_owned(),
                })
            }
        }
    }

    /// The same flow at other endpoints: a fake provider a test serves.
    ///
    /// # Errors
    /// [`ManifestError::FlowData`] for an endpoint that is not https or loopback.
    pub fn with_endpoints(&self, authorize: &str, token: &str) -> Result<Self, ManifestError> {
        let refused = |why: String| ManifestError::FlowData {
            grant: "an endpoint".to_owned(),
            why,
        };
        Ok(Self {
            authorize: endpoint(authorize).map_err(&refused)?,
            token: endpoint(token).map_err(&refused)?,
            ..self.clone()
        })
    }

    #[must_use]
    pub fn parts(&self) -> &Parts {
        &self.parts
    }

    /// The token endpoint, where the code and the refresh token are sent.
    #[must_use]
    pub fn token(&self) -> &PluginUrl {
        &self.token
    }

    /// The names the client's id and secret are kept under.
    #[must_use]
    pub fn client(&self) -> (&CredentialName, &CredentialName) {
        (&self.client_id, &self.client_secret)
    }

    /// The consent page's URL for `account`, asking for `wanted`, bound to `state` and to the
    /// verifier whose `challenge` it carries, with the parameters the flow declares: a provider
    /// that issues a refresh token only for `access_type=offline` has it there.
    ///
    /// # Errors
    /// [`UnknownPart`] for a part this flow does not declare.
    pub fn authorize<'a>(
        &self,
        client: &ClientId,
        redirect: &str,
        (state, challenge): (&State, &Challenge),
        wanted: impl IntoIterator<Item = &'a str>,
        account: &EmailAddress,
    ) -> Result<String, UnknownPart> {
        let scope = self.parts.requested(wanted)?;
        let mut fields: Vec<(&str, &str)> = vec![
            ("client_id", client.as_str()),
            ("redirect_uri", redirect),
            ("response_type", "code"),
            ("scope", &scope),
            ("state", state.as_str()),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
            ("login_hint", account.as_str()),
        ];
        fields.extend(
            self.extra
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str())),
        );
        Ok(format!(
            "{}?{}",
            self.authorize,
            suzatary_base::form::encode_form(&fields)
        ))
    }

    /// The token request that trades `code` for a grant: the client, the verifier the consent's
    /// challenge was made from and the redirect the consent named (RFC 6749 §4.1.3).
    #[must_use]
    pub fn exchange(
        &self,
        client: &Client,
        code: &Code,
        verifier: &Verifier,
        redirect: &str,
    ) -> FormPost {
        FormPost {
            url: self.token.to_string(),
            form: owned(&[
                ("grant_type", "authorization_code"),
                ("code", code.expose()),
                ("client_id", client.id.as_str()),
                ("client_secret", client.secret.expose()),
                ("redirect_uri", redirect),
                ("code_verifier", verifier.expose()),
            ]),
        }
    }

    /// The token request that trades a refresh token for an access token limited to the scopes
    /// of `needs`, so a token minted for one bundle carries none of another's parts of the same
    /// grant (RFC 9700 §2.3). Needs of no part send no `scope`, which asks for every scope the
    /// grant holds (RFC 6749 §6): the built-in Google path does this until stage 6 deletes it.
    #[must_use]
    pub fn refresh(&self, client: &Client, token: &RefreshToken, needs: &Needs) -> FormPost {
        let mut form = owned(&[
            ("grant_type", "refresh_token"),
            ("client_id", client.id.as_str()),
            ("client_secret", client.secret.expose()),
            ("refresh_token", token.expose()),
        ]);
        if !needs.parts().is_empty() {
            form.push(("scope".to_owned(), needs.scope().to_owned()));
        }
        FormPost {
            url: self.token.to_string(),
            form,
        }
    }

    /// Read the exchange's answer: a grant holding a refresh token, naming `asked` as its
    /// verified address in its `id_token`.
    ///
    /// The `id_token` came straight from the token endpoint over TLS, so its claims are read
    /// without checking its signature (OIDC Core, section 3.1.3.7).
    ///
    /// # Errors
    /// The provider's refusal (an `invalid_grant` for a code used twice or past its time), or a
    /// grant that holds no refresh token, names no verified account, or names another account
    /// than `asked`.
    pub fn read_exchange(
        &self,
        answered: &Answered,
        asked: &EmailAddress,
    ) -> Result<Exchanged, OauthError> {
        if let Some(refused) = refusal(answered) {
            return Err(refused);
        }
        let field = |name: &str| answered.body.get(name).and_then(serde_json::Value::as_str);
        let unreadable = |why: &str| OauthError::Unreadable {
            step: "token",
            why: why.to_owned(),
        };
        field("access_token").ok_or_else(|| unreadable("no access_token"))?;
        let refresh = field("refresh_token")
            .and_then(RefreshToken::parse)
            .ok_or_else(|| unreadable("the grant carried no refresh token to keep"))?;
        let account = field("id_token")
            .and_then(verified_email)
            .ok_or_else(|| unreadable("the grant names no verified account"))?;
        if !account.as_str().eq_ignore_ascii_case(asked.as_str()) {
            return Err(OauthError::Refused {
                code: "wrong_account".to_owned(),
                description: format!(
                    "the provider signed in {account}, and this sign-in was for {asked}: sign in \
                     again and choose {asked} on the provider's page"
                ),
            });
        }
        Ok(Exchanged {
            refresh,
            granted: self.parts.granted(field("scope").unwrap_or_default()),
            account,
        })
    }
}

fn owned(fields: &[(&str, &str)]) -> Vec<(String, String)> {
    fields
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
}

/// The `email` an ID token's claims name, when they also say it is verified.
fn verified_email(id_token: &str) -> Option<EmailAddress> {
    let payload = id_token.split('.').nth(1)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .ok()?;
    let claims: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let verified = match claims.get("email_verified") {
        Some(serde_json::Value::Bool(verified)) => *verified,
        Some(serde_json::Value::String(verified)) => verified == "true",
        _ => false,
    };
    verified
        .then(|| claims.get("email").and_then(serde_json::Value::as_str))
        .flatten()
        .and_then(|email| EmailAddress::new(email).ok())
}

#[cfg(test)]
mod tests {
    use suzatary_testkit::world::Fixed;
    use suzatary_testkit::world::mail::ada_address as ada;

    use super::*;
    use crate::{Callback, ClientSecret};

    const TABLE: &str = r#"
        kind = "auth-code"
        authorize = "https://auth.example.test/authorize"
        token = "https://auth.example.test/token"
        client-id = "PLUGIN_BANK_CLIENT_ID"
        client-secret = "PLUGIN_BANK_CLIENT_SECRET"
        [extra]
        access_type = "offline"
        [[parts]]
        name = "statements"
        sentence = "its statements"
        scopes = ["https://api.example.test/statements"]
        [[parts]]
        name = "payments"
        sentence = "its payments"
        scopes = ["https://api.example.test/pay.read", "https://api.example.test/pay.write"]
    "#;

    fn flow() -> AuthCode {
        AuthCode::from_toml(&PluginName::known("bank"), "PLUGIN_BANK_GRANT", TABLE).expect("a flow")
    }

    fn client() -> Client {
        Client {
            id: ClientId::parse("client-1").expect("an id"),
            secret: ClientSecret::parse("client-secret-1").expect("a secret"),
        }
    }

    fn id_token(claims: &serde_json::Value) -> String {
        let part = |value: &serde_json::Value| {
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(value.to_string())
        };
        format!(
            "{}.{}.signature",
            part(&serde_json::json!({"alg": "RS256"})),
            part(claims)
        )
    }

    fn granted(email: &str, scope: &str) -> Answered {
        Answered {
            status: 200,
            body: serde_json::json!({
                "access_token": "ya29.access",
                "refresh_token": "1//refresh",
                "expires_in": 3599,
                "scope": scope,
                "id_token": id_token(&serde_json::json!({"email": email, "email_verified": true})),
            }),
        }
    }

    fn field<'a>(post: &'a FormPost, name: &str) -> &'a str {
        post.form
            .iter()
            .find(|(key, _)| key == name)
            .map_or("", |(_, value)| value.as_str())
    }

    /// Security boundary: the consent carries the challenge and never the verifier, the redirect
    /// the box derived, the flow's own parameters and the parts asked for, and nothing else.
    #[test]
    fn the_consent_asks_with_the_challenge_and_never_the_verifier() {
        let verifier = Verifier::draw(&Fixed(7)).expect("a verifier");
        let state = State::draw(&Fixed(8)).expect("a state");
        let url = flow()
            .authorize(
                &client().id,
                "https://box.example.test/api/oauth/callback",
                (&state, &verifier.challenge()),
                ["statements"],
                &ada(),
            )
            .expect("a declared part");
        assert!(
            url.starts_with("https://auth.example.test/authorize?client_id=client-1&"),
            "{url}"
        );
        for part in [
            "redirect_uri=https%3A%2F%2Fbox.example.test%2Fapi%2Foauth%2Fcallback&",
            "response_type=code&",
            &format!("state={}&", state.as_str()),
            &format!("code_challenge={}&", verifier.challenge().as_str()),
            "code_challenge_method=S256&",
            "access_type=offline",
            "login_hint=ada%40example.test",
            "scope=openid%20email%20https%3A%2F%2Fapi.example.test%2Fstatements&",
        ] {
            assert!(url.contains(part), "{part} in {url}");
        }
        assert!(!url.contains("pay"), "{url}");
        assert!(!url.contains(verifier.expose()), "{url}");
        assert!(!url.contains("client-secret"), "{url}");
        assert_eq!(
            flow().authorize(
                &client().id,
                "https://box.example.test/cb",
                (&state, &verifier.challenge()),
                ["photos"],
                &ada()
            ),
            Err(UnknownPart("photos".to_owned()))
        );
    }

    #[test]
    fn the_exchange_sends_the_verifier_and_the_same_redirect_to_the_declared_endpoint() {
        let Ok(Callback::Code { code, .. }) = Callback::of_query(
            Some("dBjftJeZ4CVP-mJ92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            Some("4/0Ab-code"),
            None,
        ) else {
            panic!("a code");
        };
        let verifier = Verifier::draw(&Fixed(9)).expect("a verifier");
        let post = flow().exchange(&client(), &code, &verifier, "https://box.example.test/cb");
        assert_eq!(post.url, "https://auth.example.test/token");
        assert_eq!(field(&post, "grant_type"), "authorization_code");
        assert_eq!(field(&post, "code"), "4/0Ab-code");
        assert_eq!(field(&post, "code_verifier"), verifier.expose());
        assert_eq!(field(&post, "redirect_uri"), "https://box.example.test/cb");
        assert_eq!(field(&post, "client_secret"), "client-secret-1");
        let table = flow();
        let needs = (table.parts())
            .needs(&BTreeSet::from(["statements".to_owned()]))
            .expect("a declared part");
        let refresh = table.refresh(
            &client(),
            &RefreshToken::parse("1//r").expect("a token"),
            &needs,
        );
        assert_eq!(field(&refresh, "grant_type"), "refresh_token");
        assert_eq!(
            field(&refresh, "scope"),
            "https://api.example.test/statements"
        );
    }

    #[test]
    fn a_grant_is_read_into_its_token_its_parts_and_its_account() {
        let table = flow();
        let scopes = table.parts().requested(table.parts().all()).expect("parts");
        let read = table
            .read_exchange(&granted("ada@example.test", &scopes), &ada())
            .expect("a grant");
        assert_eq!(read.refresh.expose(), "1//refresh");
        assert_eq!(read.account, ada());
        assert_eq!(
            read.granted,
            BTreeSet::from(["payments".to_owned(), "statements".to_owned()])
        );
        assert!(!format!("{read:?}").contains("1//refresh"));
        let some = scopes.replace("https://api.example.test/pay.write", "");
        let partial = table
            .read_exchange(&granted("ada@example.test", &some), &ada())
            .expect("a grant");
        assert_eq!(partial.granted, BTreeSet::from(["statements".to_owned()]));
    }

    /// A code used twice is the provider's `invalid_grant`, carried whole.
    #[test]
    fn a_grant_for_another_account_or_without_a_refresh_token_is_refused() {
        let table = flow();
        let wrong = table
            .read_exchange(&granted("eve@example.test", "openid"), &ada())
            .expect_err("another account");
        assert!(wrong.to_string().contains("eve@example.test"), "{wrong}");
        let mut unverified = granted("ada@example.test", "openid");
        unverified.body["id_token"] = serde_json::Value::String(id_token(
            &serde_json::json!({"email": "ada@example.test", "email_verified": false}),
        ));
        assert!(table.read_exchange(&unverified, &ada()).is_err());
        let mut no_refresh = granted("ada@example.test", "openid");
        no_refresh.body["refresh_token"] = serde_json::Value::Null;
        assert!(table.read_exchange(&no_refresh, &ada()).is_err());
        let replayed = Answered {
            status: 400,
            body: serde_json::json!({"error": "invalid_grant", "error_description": "Malformed auth code."}),
        };
        assert_eq!(
            table.read_exchange(&replayed, &ada()),
            Err(OauthError::Refused {
                code: "invalid_grant".to_owned(),
                description: "Malformed auth code.".to_owned(),
            })
        );
    }
}
