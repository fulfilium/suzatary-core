//! What one consent asks of a provider, as a flow declares it: named parts, each the scopes it
//! needs and the words that tell the owner what it is.

use std::collections::{BTreeMap, BTreeSet};

use suzatary_health::health::plugin::ManifestError;

/// Asked beside every consent, so the grant names the account it was given for (OIDC Core).
const IDENTITY: [&str; 2] = ["openid", "email"];

/// The longest part name.
const LONGEST: usize = 32;

/// Whether `text` is a part's name, as a stored consent spells it: a lowercase letter, then
/// lowercase letters, digits or `-`.
fn named(text: &str) -> bool {
    let mut bytes = text.bytes();
    bytes.next().is_some_and(|first| first.is_ascii_lowercase())
        && text.len() <= LONGEST
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// What one part is: its scopes, all needed for the part to be held, and its sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartDef {
    scopes: Vec<String>,
    sentence: String,
}

impl PartDef {
    /// The provider's scopes; a grant holds the part only when it holds every one.
    #[must_use]
    pub fn scopes(&self) -> &[String] {
        &self.scopes
    }

    /// What holding the part lets the box do, in the owner's words.
    #[must_use]
    pub fn sentence(&self) -> &str {
        &self.sentence
    }
}

/// A part a consent was asked for and the flow does not declare.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0:?} is not a part this flow declares")]
pub struct UnknownPart(pub String);

/// Some of a flow's parts, as one use of its grant signs in for, with their scopes: none for a
/// flow that declares no parts. Only [`Parts::needs`] makes a non-empty one, so each part is
/// one its flow declares.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Needs {
    parts: BTreeSet<String>,
    /// Each part's scopes, space-separated: what a refresh asks for when it narrows an access
    /// token to these parts (RFC 6749 §6).
    scope: String,
}

impl Needs {
    #[must_use]
    pub fn parts(&self) -> &BTreeSet<String> {
        &self.parts
    }

    pub(crate) fn scope(&self) -> &str {
        &self.scope
    }
}

/// The parts a flow declares, by name. Never empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parts(BTreeMap<String, PartDef>);

impl Parts {
    /// The parts a table lists, each `(name, sentence, scopes)`.
    ///
    /// # Errors
    /// [`ManifestError::FlowData`] for no part, a name that is none or listed twice, a part with
    /// no scope, or a scope that is not one token of printable ASCII.
    pub fn declare<'a>(
        grant: &str,
        parts: impl IntoIterator<Item = (&'a str, &'a str, &'a [String])>,
    ) -> Result<Self, ManifestError> {
        let refused = |why: String| ManifestError::FlowData {
            grant: grant.to_owned(),
            why,
        };
        let mut declared = BTreeMap::new();
        for (name, sentence, scopes) in parts {
            if !named(name) {
                return Err(refused(format!("{name:?} is no part name")));
            }
            let token = |scope: &String| {
                !scope.is_empty() && scope.bytes().all(|byte| byte.is_ascii_graphic())
            };
            if scopes.is_empty() || !scopes.iter().all(token) {
                return Err(refused(format!(
                    "the part {name} has no scopes of printable text"
                )));
            }
            let def = PartDef {
                scopes: scopes.to_vec(),
                sentence: sentence.to_owned(),
            };
            if declared.insert(name.to_owned(), def).is_some() {
                return Err(refused(format!("the part {name} is listed twice")));
            }
        }
        if declared.is_empty() {
            return Err(refused("it declares no part".to_owned()));
        }
        Ok(Self(declared))
    }

    /// The part called `name`, if it is declared.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&PartDef> {
        self.0.get(name)
    }

    /// Every part's name, in order.
    pub fn all(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    /// The `scope` parameter for a consent asking `wanted`: the account's identity, then each
    /// part's scopes.
    ///
    /// # Errors
    /// [`UnknownPart`] for a part this does not declare.
    pub fn requested<'a>(
        &self,
        wanted: impl IntoIterator<Item = &'a str>,
    ) -> Result<String, UnknownPart> {
        let parts = self.scope(wanted)?;
        Ok(format!("{} {parts}", IDENTITY.join(" ")))
    }

    /// The parts `wanted` names, with the scopes they need.
    ///
    /// # Errors
    /// [`UnknownPart`] for a part this does not declare.
    pub fn needs(&self, wanted: &BTreeSet<String>) -> Result<Needs, UnknownPart> {
        Ok(Needs {
            scope: self.scope(wanted.iter().map(String::as_str))?,
            parts: wanted.clone(),
        })
    }

    fn scope<'a>(&self, wanted: impl IntoIterator<Item = &'a str>) -> Result<String, UnknownPart> {
        let mut scopes: Vec<&str> = Vec::new();
        for name in wanted {
            let def = self.get(name).ok_or_else(|| UnknownPart(name.to_owned()))?;
            scopes.extend(def.scopes.iter().map(String::as_str));
        }
        Ok(scopes.join(" "))
    }

    /// The parts a grant holds, read from the provider's space-separated `scope`: a part is held
    /// when every scope it needs is, so a part unticked on the consent page is not.
    #[must_use]
    pub fn granted(&self, scope: &str) -> BTreeSet<String> {
        let held: BTreeSet<&str> = scope.split_ascii_whitespace().collect();
        self.0
            .iter()
            .filter(|(_, def)| def.scopes.iter().all(|scope| held.contains(scope.as_str())))
            .map(|(part, _)| part.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts() -> Parts {
        let mail = ["https://api.example.test/mail".to_owned()];
        let calendar = [
            "https://api.example.test/cal.read".to_owned(),
            "https://api.example.test/cal.write".to_owned(),
        ];
        Parts::declare(
            "G",
            [
                ("mail", "its mail", &mail[..]),
                ("calendar", "its calendars", &calendar[..]),
            ],
        )
        .expect("parts")
    }

    /// A part is held only whole, and a consent asks identity first, then each part's scopes.
    #[test]
    fn a_part_is_granted_only_whole() {
        let table = parts();
        let all: BTreeSet<String> = table.all().map(str::to_owned).collect();
        let asked = table.requested(table.all()).expect("known parts");
        assert!(asked.starts_with("openid email "), "{asked}");
        assert_eq!(table.granted(&asked), all);
        let without_write = asked.replace("https://api.example.test/cal.write", "");
        assert_eq!(
            table.granted(&without_write),
            BTreeSet::from(["mail".to_owned()])
        );
        assert!(table.granted("openid email").is_empty());
        assert_eq!(
            table.requested(["photos"]),
            Err(UnknownPart("photos".to_owned()))
        );
    }

    #[test]
    fn a_table_of_parts_is_refused_when_it_holds_none_or_a_bad_one() {
        let scopes = ["a".to_owned()];
        let none: [String; 0] = [];
        let declare = |parts: Vec<(&'static str, &[String])>| {
            Parts::declare(
                "G",
                parts.into_iter().map(|(name, scopes)| (name, "s", scopes)),
            )
        };
        assert!(declare(vec![]).is_err());
        assert!(declare(vec![("Mail", &scopes[..])]).is_err());
        assert!(declare(vec![("mail", &none[..])]).is_err());
        assert!(declare(vec![("mail", &["a b".to_owned()][..])]).is_err());
        assert!(declare(vec![("mail", &scopes[..]), ("mail", &scopes[..])]).is_err());
    }
}
