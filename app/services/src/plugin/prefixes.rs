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

    /// Whether `url`'s path starts with a prefix and stays under it.
    #[must_use]
    pub fn admits(&self, url: &PluginUrl) -> bool {
        let path = url.rest().split('?').next().unwrap_or_default();
        stays(path) && self.0.iter().any(|prefix| path.starts_with(&prefix.0))
    }
}

/// Whether a server that decodes and resolves `path` stays under every prefix of it: no segment
/// decodes to `.`, `..` or one that holds a slash.
pub(crate) fn stays(path: &str) -> bool {
    let lowered = path.to_ascii_lowercase().replace("%2e", ".");
    !["%2f", "%5c", "\\"]
        .iter()
        .any(|slash| lowered.contains(slash))
        && lowered
            .split('/')
            .all(|segment| segment != "." && segment != "..")
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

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

    /// A segment, as it is written and as a server reads it.
    fn segment() -> impl Strategy<Value = (String, String)> {
        let piece = prop::sample::select(vec![
            ("a", "a"),
            ("%61", "a"),
            ("%25", "%"),
            (".", "."),
            ("%2e", "."),
            ("%2E", "."),
            ("%2f", "/"),
            ("%5C", "/"),
            ("\\", "/"),
        ]);
        prop::collection::vec(piece, 0..4).prop_map(|pieces| pieces.into_iter().unzip())
    }

    /// The segments that a server which resolves `.` and `..` arrives at.
    fn resolved(path: &str) -> Vec<&str> {
        path.split('/').fold(Vec::new(), |mut at, segment| {
            match segment {
                "." => {}
                ".." => {
                    at.pop();
                }
                name => at.push(name),
            }
            at
        })
    }

    proptest! {
        /// A path stays exactly when each of its segments, read by a server, is still in its
        /// place. So a path that stays is under every prefix it is written under.
        #[test]
        fn a_path_stays_when_a_server_finds_each_segment_in_its_place(
            segments in prop::collection::vec(segment(), 1..6),
        ) {
            let (written, read): (Vec<String>, Vec<String>) = segments.into_iter().unzip();
            prop_assert_eq!(
                stays(&written.join("/")),
                resolved(&read.join("/")) == read,
                "{}", written.join("/")
            );
        }
    }
}
