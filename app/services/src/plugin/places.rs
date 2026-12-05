//! Where a grant may be sent: one server, or one origin under some path prefixes.

use std::fmt;

use suzatary_health::health::plugin::{ManifestError, Origin, Server};

use suzatary_health::health::plugin::PluginUrl;

use super::Prefixes;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Places {
    /// One IMAP or SMTP server.
    Server(Server),
    /// The URLs of one origin whose path starts with one of the prefixes.
    Paths { origin: Origin, prefixes: Prefixes },
}

/// A place a door asks a grant to reach.
#[derive(Debug, Clone, Copy)]
pub enum Place<'a> {
    Server(&'a Server),
    Url(&'a PluginUrl),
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
            (None, Some(origin)) if !paths.is_empty() => Ok(Places::Paths {
                origin: Origin::parse(origin)?,
                prefixes: Prefixes::parse(paths)?,
            }),
            (Some(_) | None, _) => Err(unplaced()),
        }
    }

    /// Whether `place` is one of these.
    #[must_use]
    pub fn admits(&self, place: Place<'_>) -> bool {
        match (self, place) {
            (Places::Server(server), Place::Server(asked)) => server == asked,
            (Places::Paths { origin, prefixes }, Place::Url(url)) => {
                url.origin() == origin && prefixes.admits(url)
            }
            (Places::Server(_), Place::Url(_)) | (Places::Paths { .. }, Place::Server(_)) => false,
        }
    }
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

    #[test]
    fn a_url_place_is_one_origin_under_its_prefixes() {
        let places = Places::parse(
            "G",
            None,
            Some("https://api.example.test"),
            &["/calendar/v3/".to_owned()],
        )
        .expect("places");
        let at = |url: &str| places.admits(Place::Url(&PluginUrl::parse(url).expect("a url")));
        assert!(at("https://api.example.test/calendar/v3/events"));
        assert!(!at("https://other.example.test/calendar/v3/events"));
        assert!(!at("http://api.example.test/calendar/v3/events"));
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
