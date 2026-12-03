//! Where a grant may be sent: one server, or one origin under some path prefixes.

use std::collections::BTreeSet;
use std::fmt;

use suzatary_health::health::plugin::{ManifestError, Origin, Server};

use super::PluginUrl;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Places {
    /// One IMAP or SMTP server.
    Server(Server),
    /// The URLs of one origin whose path starts with one of the prefixes, never empty.
    Paths {
        origin: Origin,
        prefixes: BTreeSet<PathPrefix>,
    },
}

/// A place a door asks a grant to reach.
#[derive(Debug, Clone, Copy)]
pub enum Place<'a> {
    Server(&'a Server),
    Url(&'a PluginUrl),
}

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

impl Places {
    /// The places a manifest's grant table names: exactly one of a `server`, or an `origin` with
    /// its `paths`.
    ///
    /// # Errors
    /// [`ManifestError::GrantPlaces`] when the table names neither or both, or no path; the
    /// parse error of the server, the origin or a path.
    pub fn parse(
        grant: &str,
        server: Option<&str>,
        origin: Option<&str>,
        paths: &[String],
    ) -> Result<Self, ManifestError> {
        let unplaced = || ManifestError::GrantPlaces(grant.to_owned());
        match (server, origin) {
            (Some(server), None) if paths.is_empty() => Ok(Places::Server(Server::parse(server)?)),
            (None, Some(origin)) if !paths.is_empty() => {
                let origin = Origin::parse(origin)?;
                let prefixes = paths
                    .iter()
                    .map(|path| PathPrefix::parse(path))
                    .collect::<Result<BTreeSet<_>, _>>()?;
                Ok(Places::Paths { origin, prefixes })
            }
            (Some(_) | None, _) => Err(unplaced()),
        }
    }

    /// Whether `place` is one of these.
    ///
    /// A URL is admitted when its origin is this one and its path starts with a prefix. A path
    /// with a segment that decodes to `.`, `..` or a slash is never admitted, since a server may
    /// resolve it out of the prefix.
    #[must_use]
    pub fn admits(&self, place: Place<'_>) -> bool {
        match (self, place) {
            (Places::Server(server), Place::Server(asked)) => server == asked,
            (Places::Paths { origin, prefixes }, Place::Url(url)) => {
                let path = url.rest().split('?').next().unwrap_or_default();
                url.origin() == origin
                    && path.split('/').all(stays)
                    && prefixes.iter().any(|prefix| path.starts_with(&prefix.0))
            }
            (Places::Server(_), Place::Url(_)) | (Places::Paths { .. }, Place::Server(_)) => false,
        }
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

impl fmt::Display for Place<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Place::Server(server) => write!(f, "{server}"),
            Place::Url(url) => write!(f, "{}", url.origin()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(prefixes: &[&str]) -> Places {
        let prefixes: Vec<String> = prefixes.iter().map(|p| (*p).to_owned()).collect();
        Places::parse("G", None, Some("https://api.example.test"), &prefixes).expect("places")
    }

    fn admits(places: &Places, url: &str) -> bool {
        places.admits(Place::Url(&PluginUrl::parse(url).expect("a url")))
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
            ("https://other.example.test/calendar/v3/events", false),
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

    #[test]
    fn a_grant_names_one_kind_of_place() {
        let server = Some("imap.example.test:993");
        let origin = Some("https://api.example.test");
        let some = ["/v1/".to_owned()];
        assert!(matches!(
            Places::parse("G", server, None, &[]),
            Ok(Places::Server(_))
        ));
        for (server, origin, paths) in [
            (None, None, &[][..]),
            (server, origin, &some[..]),
            (server, None, &some[..]),
            (None, origin, &[]),
        ] {
            assert_eq!(
                Places::parse("G", server, origin, paths),
                Err(ManifestError::GrantPlaces("G".to_owned()))
            );
        }
    }
}
