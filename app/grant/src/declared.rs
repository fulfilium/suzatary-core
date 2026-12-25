//! What every flow checks of what a bundle declares, and how it refuses it.

use suzatary_health::health::plugin::{ManifestError, PluginUrl};

/// The refusal of what `grant`'s flow declares, for the reason it is given.
pub(crate) fn refused(grant: &str) -> impl Fn(String) -> ManifestError {
    move |why| ManifestError::FlowData {
        grant: grant.to_owned(),
        why,
    }
}

/// Whether `text` is one token of printable ASCII.
pub(crate) fn token(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_graphic())
}

/// The token endpoint `text` names, which must be https or loopback.
pub(crate) fn endpoint(text: &str) -> Result<PluginUrl, String> {
    PluginUrl::parse(text)
        .filter(|url| url.origin().is_confidential())
        .ok_or_else(|| format!("{text:?} is not an https or loopback URL"))
}

/// `scope`, when it is printable text and not empty.
pub(crate) fn scope(scope: &str) -> Result<String, String> {
    if scope.is_empty()
        || !scope
            .bytes()
            .all(|byte| byte == b' ' || byte.is_ascii_graphic())
    {
        return Err("the scope is not printable text".to_owned());
    }
    Ok(scope.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flow_names_a_confidential_endpoint_and_a_plain_scope() {
        for bad in [
            "http://login.example.test/token",
            "ftp://login.example.test/token",
            "",
        ] {
            assert!(endpoint(bad).is_err(), "{bad:?}");
        }
        assert!(endpoint("https://login.example.test/token").is_ok());
        assert!(endpoint("http://127.0.0.1:9/token").is_ok());
        for bad in ["", "a\nb"] {
            assert!(scope(bad).is_err(), "{bad:?}");
        }
        assert!(scope("a b").is_ok());
    }
}
