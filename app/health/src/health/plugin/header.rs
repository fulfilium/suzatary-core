//! A header a plugin may send: a name its manifest declares, never one that carries an identity or
//! frames the message.

use std::fmt;

use super::ManifestError;

/// The most bytes of a header's value.
pub const MAX_HEADER_VALUE: usize = 1024;

/// Names the host sets itself or that name who sends or how the bytes travel. `Proxy-*` is
/// refused by its prefix.
const FORBIDDEN: [&str; 12] = [
    "authorization",
    "cookie",
    "set-cookie",
    "host",
    "content-length",
    "connection",
    "keep-alive",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
    "expect",
];

/// A header name, lowercase: letters, digits and `-`, none of the names a plugin must not send.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HeaderName(String);

impl HeaderName {
    /// # Errors
    /// [`ManifestError::BadHeader`] for text that is not such a name.
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let lowered = text.to_ascii_lowercase();
        let plain = !lowered.is_empty()
            && lowered.len() <= 64
            && lowered
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
        if plain && !FORBIDDEN.contains(&lowered.as_str()) && !lowered.starts_with("proxy-") {
            Ok(Self(lowered))
        } else {
            Err(ManifestError::BadHeader(text.to_owned()))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for HeaderName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Whether `value` may go on a header line: printable ASCII, and not over [`MAX_HEADER_VALUE`].
#[must_use]
pub fn printable(value: &str) -> bool {
    value.len() <= MAX_HEADER_VALUE && value.bytes().all(|byte| (0x20..0x7f).contains(&byte))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Security boundary: no manifest declares a header that carries an identity or frames the
    /// message, whatever its case.
    #[test]
    fn a_header_that_carries_an_identity_is_never_declared() {
        for good in [
            "Accept",
            "if-none-match",
            "X-Goog-Api-Client",
            "accept-language",
        ] {
            assert!(HeaderName::parse(good).is_ok(), "{good}");
        }
        for name in FORBIDDEN.into_iter().chain([
            "Authorization",
            "COOKIE",
            "Proxy-Authorization",
            "proxy-x",
            "x_y",
            "a b",
            "",
            "a:b",
        ]) {
            assert_eq!(
                HeaderName::parse(name),
                Err(ManifestError::BadHeader(name.to_owned())),
                "{name}"
            );
        }
        assert_eq!(
            HeaderName::parse("Accept").map(|name| name.0),
            Ok("accept".to_owned())
        );
    }

    #[test]
    fn a_value_is_one_printable_line() {
        assert!(printable("application/json, text/plain;q=0.5"));
        assert!(!printable("a\r\nHost: evil"));
        assert!(!printable("tab\there"));
        assert!(!printable("caf\u{e9}"));
        assert!(!printable(&"a".repeat(MAX_HEADER_VALUE + 1)));
    }
}
