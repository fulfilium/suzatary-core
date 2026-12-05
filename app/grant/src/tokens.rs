//! The tokens of an authorization-code grant: the refresh token the box keeps, the access token
//! it mints from it, and the one line the secret store holds of a grant.

use suzatary_base::capability::Secret;
use suzatary_mail::mail::oauth::{Answered, Lapse, OauthError};

use crate::Parts;

/// A refresh token: what the box keeps of a grant, in the secret store alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefreshToken(Secret);

impl RefreshToken {
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        (!text.is_empty() && text.len() <= 2048 && text.bytes().all(|b| b.is_ascii_graphic()))
            .then(|| Self(Secret::new(text)))
    }

    /// The token itself, for the token endpoint and the store alone.
    #[must_use]
    pub fn expose(&self) -> &str {
        self.0.expose()
    }

    #[must_use]
    pub fn secret(&self) -> &Secret {
        &self.0
    }
}

/// An access token, minted from a grant, good for `expires_in_seconds`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessToken {
    /// The token, for an API's `Authorization` header alone.
    pub token: Secret,
    pub expires_in_seconds: u64,
}

/// What a token endpoint answered a request for an access token with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refreshed {
    Token(AccessToken),
    /// A token, and a new refresh token the provider gave in place of the one it was sent.
    Rotated(AccessToken, RefreshToken),
    /// The provider ended the grant, in words only a new sign-in answers.
    Lapsed {
        code: String,
        description: String,
    },
}

impl Refreshed {
    /// Read a token endpoint's answer: a token, a lapse, or the refusal an outage is.
    ///
    /// # Errors
    /// The provider's refusal of any other kind, an answer with no `access_token`, or one whose
    /// `refresh_token` [`RefreshToken::parse`] refuses, since the box could not keep it.
    pub fn read(answered: &Answered) -> Result<Self, OauthError> {
        match refusal(answered) {
            Some(OauthError::Refused { code, description }) if Lapse::of_code(&code).is_some() => {
                Ok(Self::Lapsed { code, description })
            }
            Some(refused) => Err(refused),
            None => {
                let token = answered
                    .body
                    .get("access_token")
                    .and_then(serde_json::Value::as_str)
                    .ok_or(OauthError::Unreadable {
                        step: "token",
                        why: "no access_token".to_owned(),
                    })?;
                let access = AccessToken {
                    token: Secret::new(token),
                    expires_in_seconds: answered
                        .body
                        .get("expires_in")
                        .and_then(serde_json::Value::as_u64)
                        .unwrap_or(3600),
                };
                match answered.body.get("refresh_token") {
                    None => Ok(Self::Token(access)),
                    Some(rotated) => rotated
                        .as_str()
                        .and_then(RefreshToken::parse)
                        .map(|refresh| Self::Rotated(access, refresh))
                        .ok_or(OauthError::Unreadable {
                            step: "token",
                            why: "a refresh_token the box cannot keep".to_owned(),
                        }),
                }
            }
        }
    }
}

/// The refusal an answer is, or `None`: the provider's `error` and `error_description`, or a
/// status outside 2xx named by itself.
pub(crate) fn refusal(answered: &Answered) -> Option<OauthError> {
    let field = |name: &str| answered.body.get(name).and_then(serde_json::Value::as_str);
    match field("error") {
        Some(code) => Some(OauthError::Refused {
            code: code.to_owned(),
            description: field("error_description").unwrap_or_default().to_owned(),
        }),
        None if !(200..300).contains(&answered.status) => Some(OauthError::Refused {
            code: format!("HTTP {}", answered.status),
            description: String::new(),
        }),
        None => None,
    }
}

/// A grant as the secret store keeps it, on one line: its parts by comma, a space, and its
/// refresh token; read back only whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptGrant {
    /// The parts it holds, never none.
    pub parts: Vec<String>,
    pub refresh: RefreshToken,
}

impl KeptGrant {
    #[must_use]
    pub fn print(&self) -> Secret {
        Secret::new(format!(
            "{} {}",
            self.parts.join(","),
            self.refresh.expose()
        ))
    }

    /// `None` for text the box did not print, or one naming a part `declared` does not.
    #[must_use]
    pub fn parse(text: &str, declared: &Parts) -> Option<Self> {
        let (parts, token) = text.split_once(' ')?;
        let parts = parts
            .split(',')
            .map(|word| declared.get(word).map(|_| word.to_owned()))
            .collect::<Option<Vec<String>>>()?;
        Some(Self {
            parts,
            refresh: RefreshToken::parse(token)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declared() -> Parts {
        let scopes = ["s".to_owned()];
        Parts::declare(
            "G",
            [("mail", "m", &scopes[..]), ("calendar", "c", &scopes[..])],
        )
        .expect("parts")
    }

    /// Stored format: a kept grant reads back as printed, and as the box printed it before this
    /// module existed (`mail,calendar 1//r`).
    #[test]
    fn a_lapsed_grant_is_told_from_an_outage() {
        let lapsed = Answered {
            status: 400,
            body: serde_json::json!({"error": "invalid_grant", "error_description": "Token has been expired or revoked."}),
        };
        assert!(matches!(
            Refreshed::read(&lapsed),
            Ok(Refreshed::Lapsed { .. })
        ));
        let outage = Answered {
            status: 503,
            body: serde_json::json!({}),
        };
        assert!(Refreshed::read(&outage).is_err());
        let fresh = Answered {
            status: 200,
            body: serde_json::json!({"access_token": "ya29.a", "expires_in": 100}),
        };
        assert!(matches!(
            Refreshed::read(&fresh),
            Ok(Refreshed::Token(AccessToken {
                expires_in_seconds: 100,
                ..
            }))
        ));
        let rotated = Answered {
            status: 200,
            body: serde_json::json!({"access_token": "a", "refresh_token": "0.AAB"}),
        };
        assert!(
            matches!(Refreshed::read(&rotated), Ok(Refreshed::Rotated(_, refresh)) if refresh.expose() == "0.AAB")
        );
        let unkeepable = Answered {
            status: 200,
            body: serde_json::json!({"access_token": "a", "refresh_token": "two words"}),
        };
        assert!(Refreshed::read(&unkeepable).is_err());
    }

    #[test]
    fn a_kept_grant_reads_back_as_printed() {
        let parts = declared();
        let kept = KeptGrant::parse("mail 1//r", &parts).expect("a grant");
        assert_eq!(kept.print().expose(), "mail 1//r");
        let both = KeptGrant::parse("mail,calendar 1//r", &parts).expect("a grant");
        assert_eq!(both.parts.len(), 2);
        assert_eq!(both.print().expose(), "mail,calendar 1//r");
        for text in [
            "1//r",
            " 1//r",
            "photos 1//r",
            "mail ",
            "mail,calendar 1// r",
            "mail\n1//r",
        ] {
            assert_eq!(KeptGrant::parse(text, &parts), None, "{text:?}");
        }
    }
}
