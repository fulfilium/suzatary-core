//! Where a provider sends the owner back, and where the box starts the owner on the way.

/// The path on the app's origin every authorization-code provider sends the owner back to.
pub const CALLBACK: &str = "/api/oauth/callback";

/// The path a sign-in card's button opens, followed by the card's proposal: the box holds the
/// consent in memory alone, so no consent's state is ever stored.
pub const CONSENT: &str = "/api/oauth/consent/";

/// A callback on the app's own origin, spelt as the provider compares it with what its client
/// lists, byte for byte (RFC 9700 §2.1).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Redirect(String);

impl Redirect {
    /// `path` on the origin of `app_url`, the URL the instance serves the app at: https, or plain
    /// http on a loopback host (RFC 8252 §7.3), which only a test serves.
    ///
    /// # Errors
    /// Why `app_url` names no origin a provider can send the owner back to.
    pub fn of_app(app_url: &str, path: &str) -> Result<Self, String> {
        let (scheme, rest) = app_url
            .split_once("://")
            .ok_or_else(|| format!("{app_url:?} is no URL"))?;
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let host = authority
            .rsplit_once(':')
            .map_or(authority, |(host, port)| {
                if port.bytes().all(|byte| byte.is_ascii_digit()) {
                    host
                } else {
                    authority
                }
            });
        let named = !host.is_empty()
            && !authority.contains('@')
            && host
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-');
        let loopback = matches!(host, "127.0.0.1" | "localhost");
        let callback = || {
            Self(format!(
                "{scheme}://{}{path}",
                authority.to_ascii_lowercase()
            ))
        };
        match scheme {
            _ if !named => Err(format!(
                "{app_url:?} names no origin a provider can send the owner back to"
            )),
            "https" => Ok(callback()),
            "http" if loopback => Ok(callback()),
            "http" => Err(format!(
                "a provider sends the owner back over https, and {app_url} is plain http"
            )),
            _ => Err(format!(
                "{app_url:?} names no origin a provider can send the owner back to"
            )),
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Redirect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
