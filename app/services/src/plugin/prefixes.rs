//! The paths of one origin that a plugin or a grant reaches: a non-empty set of prefixes.
//!
//! A grant is limited to path prefixes and not only to an origin, because one origin can serve
//! many APIs: a calendar plugin allowed all of `www.googleapis.com` could also write to the
//! account's file storage there.

use std::collections::BTreeSet;

use suzatary_health::health::plugin::ManifestError;

use suzatary_health::health::plugin::PluginUrl;

/// URLs whose path starts with one of the prefixes. Never empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prefixes(BTreeSet<PathPrefix>);

/// `/`, then plain segments each followed by `/`: `/calendar/v3/`. Ending in `/` keeps
/// `/calendar/v3/` from reaching `/calendar/v30`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PathPrefix(String);

impl PathPrefix {
    /// # Errors
    /// [`ManifestError::BadPath`] for anything else, a `.` or `..` segment or an escape among it.
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        if text == "/" {
            return Ok(Self(text.to_owned()));
        }
        let bad = || ManifestError::BadPath(text.to_owned());
        let inner = text
            .strip_prefix('/')
            .and_then(|rest| rest.strip_suffix('/'))
            .ok_or_else(bad)?;
        let plain = |segment: &str| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
        };
        if inner.split('/').all(plain) {
            Ok(Self(text.to_owned()))
        } else {
            Err(bad())
        }
    }
}

impl Prefixes {
    /// # Errors
    /// [`ManifestError::BadPath`] for a prefix that is not one, or a path for no prefix at all
    /// reported as the empty text.
    pub fn parse(paths: &[String]) -> Result<Self, ManifestError> {
        let prefixes = paths
            .iter()
            .map(|path| PathPrefix::parse(path))
            .collect::<Result<BTreeSet<_>, _>>()?;
        if prefixes.is_empty() {
            Err(ManifestError::BadPath(String::new()))
        } else {
            Ok(Self(prefixes))
        }
    }

    /// Whether `url`'s path starts with a prefix.
    ///
    /// A path with a segment that decodes to `.`, `..` or a slash is never admitted, since a
    /// server may resolve it out of the prefix.
    #[must_use]
    pub fn admits(&self, url: &PluginUrl) -> bool {
        let path = url.rest().split('?').next().unwrap_or_default();
        path.split('/').all(stays) && self.0.iter().any(|prefix| path.starts_with(&prefix.0))
    }
}

/// A segment that names one place under its parent once a server decodes its escapes.
fn stays(segment: &str) -> bool {
    let lowered = segment.to_ascii_lowercase();
    let decoded = lowered.replace("%2e", ".");
    decoded != "."
        && decoded != ".."
        && !lowered.contains("%2f")
        && !lowered.contains("%5c")
        && !lowered.contains('\\')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(prefixes: &[&str]) -> Prefixes {
        let prefixes: Vec<String> = prefixes.iter().map(|p| (*p).to_owned()).collect();
        Prefixes::parse(&prefixes).expect("prefixes")
    }

    fn admits(prefixes: &Prefixes, url: &str) -> bool {
        prefixes.admits(&PluginUrl::parse(url).expect("a url"))
    }

    /// A prefix reaches the URLs under it and nothing a server could resolve out of it.
    #[test]
    fn a_prefix_admits_only_what_lies_under_it() {
        let calendar = paths(&["/calendar/v3/"]);
        for (url, admitted) in [
            ("https://api.example.test/calendar/v3/events?q=1", true),
            (
                "https://api.example.test/calendar/v3/a%40example.test/",
                true,
            ),
            ("https://api.example.test/calendar/v30/events", false),
            ("https://api.example.test/calendar/v3", false),
            ("https://api.example.test/storage/v1/b/x", false),
            (
                "https://api.example.test/calendar/v3/../../storage/v1/",
                false,
            ),
            (
                "https://api.example.test/calendar/v3/%2E%2e/storage/",
                false,
            ),
            ("https://api.example.test/calendar/v3/a%2Fb", false),
        ] {
            assert_eq!(admits(&calendar, url), admitted, "{url}");
        }
        assert!(admits(&paths(&["/"]), "https://api.example.test/anything"));
    }

    #[test]
    fn a_prefix_is_rooted_closed_and_plain() {
        for good in ["/", "/calendar/v3/", "/a.b/c-d_e~/"] {
            assert!(PathPrefix::parse(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "calendar/",
            "/calendar",
            "//",
            "/a//b/",
            "/./",
            "/../",
            "/a%2e/",
            "/a?/",
        ] {
            assert_eq!(
                PathPrefix::parse(bad),
                Err(ManifestError::BadPath(bad.to_owned())),
                "{bad}"
            );
        }
    }
}
