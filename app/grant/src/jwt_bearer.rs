//! The JWT-bearer flow (RFC 7523): a service account's key signs an assertion, and the token
//! endpoint trades it for an access token. As a bundle declares it and as a sans-I/O machine: the
//! claims, and the token request over a signed assertion. The signature is the host's.

use suzatary_base::capability::Secret;
use suzatary_health::health::plugin::ManifestError;
use suzatary_mail::mail::oauth::FormPost;

use suzatary_health::health::plugin::PluginUrl;

/// How long an assertion is good for, in seconds.
const LIFETIME: i64 = 3600;

/// A JWT-bearer flow, as a grant declares it. The grant's secret is the service account's key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JwtBearer {
    token: PluginUrl,
    scope: String,
}

/// The claims the assertion carries: exactly these five.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Claims {
    pub iss: String,
    pub scope: String,
    pub aud: String,
    pub iat: i64,
    pub exp: i64,
}

/// A service account's key, as its JSON file spells it, or that file in base64.
#[derive(Debug, Clone)]
pub struct ServiceKey {
    pub client_email: String,
    /// The RSA key, in PEM, that signs the assertion.
    pub private_key: Secret,
}

#[derive(serde::Deserialize)]
struct RawKey {
    client_email: String,
    private_key: String,
}

impl JwtBearer {
    /// The flow of the grant `grant`.
    ///
    /// # Errors
    /// [`ManifestError::FlowData`] for a token endpoint that is not https or loopback, or a scope
    /// that is not printable text.
    pub fn declare(grant: &str, token: &str, scope: &str) -> Result<Self, ManifestError> {
        let refused = |why: String| ManifestError::FlowData {
            grant: grant.to_owned(),
            why,
        };
        let token = PluginUrl::parse(token)
            .filter(|url| url.origin().is_confidential())
            .ok_or_else(|| refused(format!("{token:?} is not an https or loopback URL")))?;
        if scope.is_empty()
            || !scope
                .bytes()
                .all(|byte| byte == b' ' || byte.is_ascii_graphic())
        {
            return Err(refused("the scope is not printable text".to_owned()));
        }
        Ok(Self {
            token,
            scope: scope.to_owned(),
        })
    }

    /// The token endpoint, where the assertion is sent and which the assertion names.
    #[must_use]
    pub fn token(&self) -> &PluginUrl {
        &self.token
    }

    /// The claims of an assertion for `key`, made at `now` seconds after the Unix epoch.
    #[must_use]
    pub fn claims(&self, key: &ServiceKey, now: i64) -> Claims {
        Claims {
            iss: key.client_email.clone(),
            scope: self.scope.clone(),
            aud: self.token.to_string(),
            iat: now,
            exp: now.saturating_add(LIFETIME),
        }
    }

    /// The token request that trades a signed `assertion` for an access token.
    #[must_use]
    pub fn request(&self, assertion: &str) -> FormPost {
        FormPost {
            url: self.token.to_string(),
            form: vec![
                (
                    "grant_type".to_owned(),
                    "urn:ietf:params:oauth:grant-type:jwt-bearer".to_owned(),
                ),
                ("assertion".to_owned(), assertion.to_owned()),
            ],
        }
    }
}

impl ServiceKey {
    /// The key a secret holds, or `None` for text that is neither the file nor its base64.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        use base64::Engine as _;
        let text = text.trim();
        let json = if text.starts_with('{') {
            text.to_owned()
        } else {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(text)
                .ok()?;
            String::from_utf8(bytes).ok()?
        };
        let raw: RawKey = serde_json::from_str(&json).ok()?;
        Some(Self {
            client_email: raw.client_email,
            private_key: Secret::new(raw.private_key),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flow() -> JwtBearer {
        JwtBearer::declare(
            "G",
            "https://oauth.example.test/token",
            "https://api.example.test/push",
        )
        .expect("a flow")
    }

    #[test]
    fn the_claims_are_the_five_a_token_endpoint_wants() {
        let key = ServiceKey::parse(
            r#"{"client_email":"bot@project.example.test","private_key":"pem","project_id":"p"}"#,
        )
        .expect("a key");
        let claims = flow().claims(&key, 1_000);
        assert_eq!(
            serde_json::to_value(&claims).expect("json"),
            serde_json::json!({
                "iss": "bot@project.example.test",
                "scope": "https://api.example.test/push",
                "aud": "https://oauth.example.test/token",
                "iat": 1000,
                "exp": 4600,
            })
        );
        let post = flow().request("a.b.c");
        assert_eq!(post.url, "https://oauth.example.test/token");
        assert_eq!(post.form[1], ("assertion".to_owned(), "a.b.c".to_owned()));
    }

    #[test]
    fn a_key_is_read_from_its_file_or_its_base64_and_nothing_else() {
        use base64::Engine as _;
        let file = r#"{"client_email":"e","private_key":"k"}"#;
        let encoded = base64::engine::general_purpose::STANDARD.encode(file);
        for text in [file, &encoded, &format!("  {encoded}\n")] {
            assert!(ServiceKey::parse(text).is_some(), "{text}");
        }
        for text in ["", "{}", "not base64!", r#"{"client_email":"e"}"#] {
            assert!(ServiceKey::parse(text).is_none(), "{text}");
        }
        assert!(!format!("{:?}", ServiceKey::parse(file).expect("a key")).contains("\"k\""));
    }

    #[test]
    fn a_flow_names_a_confidential_endpoint_and_a_plain_scope() {
        for (token, scope) in [
            ("http://oauth.example.test/token", "s"),
            ("https://oauth.example.test/token", ""),
            ("https://oauth.example.test/token", "a\nb"),
        ] {
            assert!(
                JwtBearer::declare("G", token, scope).is_err(),
                "{token} {scope:?}"
            );
        }
        assert!(JwtBearer::declare("G", "http://127.0.0.1:9/token", "s").is_ok());
    }
}
