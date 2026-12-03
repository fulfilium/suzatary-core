//! A file of a bundle named by its content: `sha256:<hex>`.

use std::fmt;

use sha2::{Digest as _, Sha256};
use suzatary_health::health::plugin::ManifestError;

/// The SHA-256 of a component's or a schema's bytes, as an instance pins them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Digest([u8; 32]);

impl Digest {
    /// The digest of `bytes`.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }

    /// Parse `sha256:` and 64 lower-case hex digits.
    ///
    /// # Errors
    /// [`ManifestError::BadDigest`], naming the text.
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let bad = || ManifestError::BadDigest(text.to_owned());
        let hex = text.strip_prefix("sha256:").ok_or_else(bad)?;
        if hex.bytes().any(|b| b.is_ascii_uppercase()) {
            return Err(bad());
        }
        let mut bytes = [0; 32];
        hex::decode_to_slice(hex, &mut bytes).map_err(|_| bad())?;
        Ok(Self(bytes))
    }
}

impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "sha256:{}", hex::encode(self.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_digest_prints_and_parses_back_and_nothing_else_parses() {
        let digest = Digest::of(b"calendar");
        assert_eq!(Digest::parse(&digest.to_string()), Ok(digest));
        let hex = "0".repeat(64);
        for bad in [
            hex.clone(),
            format!("sha1:{hex}"),
            format!("sha256:{}", &hex[1..]),
            format!("sha256:{}", "A".repeat(64)),
        ] {
            assert_eq!(
                Digest::parse(&bad),
                Err(ManifestError::BadDigest(bad.clone()))
            );
        }
    }
}
