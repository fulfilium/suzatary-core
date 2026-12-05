//! The two checks every flow makes of what a bundle declares: where a token request goes, and
//! what scope it asks for.

use suzatary_health::health::plugin::PluginUrl;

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
