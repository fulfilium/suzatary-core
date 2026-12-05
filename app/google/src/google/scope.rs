//! What one consent asks Google for, and where Google sends the owner back.

use std::collections::BTreeSet;

use prodrome_data::literal::{ProdromeError, Value};
use suzatary_services::plugin::PartDef;

use prodrome_data::literal::codec::Literal;

/// One part of a Google account the box reads. What it needs of Google, and how it is told to the
/// owner, is the flow's table (`grant.toml`), which holds a part of each of these names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scope {
    /// The mail, as lieer's sync of Gmail asks for it.
    Mail,
    /// The calendars, read, and the events of the calendars the account owns, written.
    Calendar,
}

impl Scope {
    /// Every part, in the order a card lists them.
    pub const ALL: [Scope; 2] = [Scope::Mail, Scope::Calendar];

    /// The Google scopes it needs; a grant holds the part only when it holds every one.
    #[must_use]
    pub fn urls(self) -> &'static [String] {
        super::auth_code()
            .parts()
            .get(self.as_str())
            .map_or(&[], PartDef::scopes)
    }

    /// Its name, as a stored act spells it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Scope::Mail => "mail",
            Scope::Calendar => "calendar",
        }
    }

    #[must_use]
    pub fn sentence(self) -> &'static str {
        super::auth_code()
            .parts()
            .get(self.as_str())
            .map_or("", PartDef::sentence)
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|scope| scope.as_str() == text)
    }
}

/// A set of parts: what a consent asks for, or what a grant holds. Never empty when asked.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Scopes(BTreeSet<Scope>);

impl Scopes {
    /// What a Google account's connection asks for.
    #[must_use]
    pub fn all() -> Self {
        Self(Scope::ALL.into_iter().collect())
    }

    /// The parts a grant names, as the flow reads them; `None` when it names none of Google's
    /// parts, or a name that is none.
    #[must_use]
    pub fn named<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        let parts = names
            .into_iter()
            .map(Scope::parse)
            .collect::<Option<Vec<Scope>>>()?;
        Self::of(parts)
    }

    /// The parts a flow's `granted` holds that are Google's, `None` for none of them.
    #[must_use]
    pub fn held<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        Self::of(names.into_iter().filter_map(Scope::parse))
    }

    /// The parts named, `None` for none, since a consent for nothing asks Google nothing.
    #[must_use]
    pub fn of(parts: impl IntoIterator<Item = Scope>) -> Option<Self> {
        let parts: BTreeSet<Scope> = parts.into_iter().collect();
        (!parts.is_empty()).then_some(Self(parts))
    }

    /// Its parts `held` does not hold, `None` when it holds them all.
    #[must_use]
    pub fn missing(&self, held: &Scopes) -> Option<Scopes> {
        Self::of(self.iter().filter(|part| !held.contains(*part)))
    }

    #[must_use]
    pub fn contains(&self, part: Scope) -> bool {
        self.0.contains(&part)
    }

    pub fn iter(&self) -> impl Iterator<Item = Scope> + '_ {
        self.0.iter().copied()
    }

    #[must_use]
    pub fn sentence(&self) -> String {
        let parts: Vec<&str> = self.iter().map(Scope::sentence).collect();
        match parts.split_last() {
            Some((last, [])) => (*last).to_owned(),
            Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
            None => String::new(),
        }
    }
}

prodrome_data::word_literal!(Scope: Scope::ALL => |scope| scope.as_str());

// By hand: it reads its scopes in any order, where a derived set refuses all but sorted.
impl Literal for Scopes {
    fn to_value(&self) -> Value {
        self.iter().collect::<Vec<_>>().to_value()
    }

    fn from_value(value: &Value) -> Result<Self, ProdromeError> {
        Self::of(Vec::<Scope>::from_value(value)?)
            .ok_or_else(|| ProdromeError::invalid("a consent asks for some scope"))
    }
}

impl serde::Serialize for Scopes {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter().map(Scope::as_str))
    }
}

impl<'de> serde::Deserialize<'de> for Scopes {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let parts = Vec::<String>::deserialize(deserializer)?
            .iter()
            .map(|text| {
                Scope::parse(text)
                    .ok_or_else(|| serde::de::Error::custom(format!("{text:?} is no Google scope")))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Self::of(parts).ok_or_else(|| serde::de::Error::custom("a consent asks for some scope"))
    }
}

/// Where Google sends the owner back: the app's own origin and [`super::CALLBACK`], exactly,
/// since Google compares it byte for byte with what the client lists (RFC 9700 §2.1).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Literal)]
#[literal(crate = prodrome_data, new = RedirectUri::read)]
pub struct RedirectUri(String);

impl RedirectUri {
    /// The callback on the origin of `app_url`, the URL the instance serves the app at: https,
    /// or plain http on a loopback host (RFC 8252 §7.3), which only a test serves.
    pub fn of_app(app_url: &str) -> Result<Self, String> {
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
                "{scheme}://{}{}",
                authority.to_ascii_lowercase(),
                super::CALLBACK
            ))
        };
        match scheme {
            _ if !named => Err(format!(
                "{app_url:?} names no origin Google can send the owner back to"
            )),
            "https" => Ok(callback()),
            "http" if loopback => Ok(callback()),
            "http" => Err(format!(
                "Google sends the owner back over https, and {app_url} is plain http"
            )),
            _ => Err(format!(
                "{app_url:?} names no origin Google can send the owner back to"
            )),
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for RedirectUri {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl RedirectUri {
    /// A callback read back: refused unless it is the callback on an origin, spelt as
    /// [`RedirectUri::of_app`] spells it.
    #[allow(
        clippy::needless_pass_by_value,
        reason = "the derived read passes what it read"
    )]
    fn read(text: String) -> Result<Self, ProdromeError> {
        let read = text
            .strip_suffix(super::CALLBACK)
            .ok_or_else(|| ProdromeError::invalid(format!("{text:?} is not the callback")))
            .and_then(|origin| Self::of_app(origin).map_err(ProdromeError::invalid))?;
        if read.0 == text {
            Ok(read)
        } else {
            Err(ProdromeError::invalid(format!(
                "{text:?} is not spelt as the box spells a callback"
            )))
        }
    }
}

impl serde::Serialize for RedirectUri {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> serde::Deserialize<'de> for RedirectUri {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::read(text).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_redirect_is_the_apps_origin_and_the_callback() {
        for (app, redirect) in [
            (
                "https://box.example.test/",
                "https://box.example.test/api/oauth/google/callback",
            ),
            (
                "https://Box.Example.test:8443/#/inbox",
                "https://box.example.test:8443/api/oauth/google/callback",
            ),
            (
                "http://127.0.0.1:8787",
                "http://127.0.0.1:8787/api/oauth/google/callback",
            ),
        ] {
            assert_eq!(
                RedirectUri::of_app(app).map(|uri| uri.0),
                Ok(redirect.to_owned())
            );
        }
        for app in [
            "http://box.example.test/",
            "box.example.test",
            "https://user@box.example.test/",
            "https:///",
            "javascript://x",
        ] {
            assert!(RedirectUri::of_app(app).is_err(), "{app}");
        }
    }

    #[test]
    fn a_stored_redirect_round_trips_and_nothing_else_reads() {
        let uri = RedirectUri::of_app("https://box.example.test").expect("a callback");
        assert_eq!(RedirectUri::from_value(&uri.to_value()), Ok(uri));
        for text in [
            "https://box.example.test/elsewhere",
            "https://BOX.example.test/api/oauth/google/callback",
            "http://box.example.test/api/oauth/google/callback",
        ] {
            assert!(
                RedirectUri::from_value(&Value::str(text)).is_err(),
                "{text}"
            );
        }
    }

    /// The flow's table declares each part of [`Scope`] with scopes and a sentence, and a grant of
    /// them all reads back as all of them.
    #[test]
    fn every_scope_is_a_part_the_flow_declares() {
        let flow = crate::google::auth_code();
        for scope in Scope::ALL {
            assert!(!scope.urls().is_empty(), "{scope:?}");
            assert!(!scope.sentence().is_empty(), "{scope:?}");
        }
        assert_eq!(flow.parts().all().count(), Scope::ALL.len());
        let asked = flow
            .parts()
            .requested(Scope::ALL.map(Scope::as_str))
            .expect("declared parts");
        let held = flow.parts().granted(&asked);
        let named: BTreeSet<Scope> = held
            .iter()
            .filter_map(|part| Scope::parse(part.as_str()))
            .collect();
        assert_eq!(named, Scope::ALL.into_iter().collect());
    }

    #[test]
    fn scopes_round_trip_and_read_in_words() {
        let all = Scopes::all();
        assert_eq!(Scopes::from_value(&all.to_value()), Ok(all.clone()));
        assert_eq!(
            all.sentence(),
            "its mail (read and send) and its calendars (view and edit)"
        );
        assert!(Scopes::from_value(&Vec::<String>::new().to_value()).is_err());
        assert!(Scopes::from_value(&vec!["photos".to_owned()].to_value()).is_err());
    }
}
