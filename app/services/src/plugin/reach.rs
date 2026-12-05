//! How far into one origin a plugin may send a request: all of it, or under path prefixes.

use suzatary_health::health::plugin::PluginUrl;

use super::Prefixes;

/// What a manifest declares of one origin. An origin declared both ways is refused when the
/// manifest is read, so a value of this type is the whole of what an origin allows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Reach {
    /// Every path, as an `origins` entry declares.
    Whole,
    /// Only the paths under a prefix, as a `reach` table declares.
    Under(Prefixes),
}

impl Reach {
    /// Whether a request to `url`, which is already of this origin, may be sent.
    #[must_use]
    pub(crate) fn admits(&self, url: &PluginUrl) -> bool {
        match self {
            Reach::Whole => true,
            Reach::Under(prefixes) => prefixes.admits(url),
        }
    }
}
