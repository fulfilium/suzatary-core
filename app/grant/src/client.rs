//! The OAuth client a flow signs in as: an id, and the secret only the token endpoint is sent.

use suzatary_base::capability::Secret;

/// The longest id or secret the box keeps.
const LONGEST: usize = 256;

fn printable(text: &str) -> bool {
    !text.is_empty() && text.len() <= LONGEST && text.bytes().all(|byte| byte.is_ascii_graphic())
}

/// A client's id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientId(String);

impl ClientId {
    /// `None` for text that is not one printable token.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        printable(text).then(|| Self(text.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A client's secret: a value only the token endpoint is sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientSecret(Secret);

impl ClientSecret {
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        printable(text).then(|| Self(Secret::new(text)))
    }

    /// The secret itself, for the token request alone.
    #[must_use]
    pub fn expose(&self) -> &str {
        self.0.expose()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    pub id: ClientId,
    pub secret: ClientSecret,
}
