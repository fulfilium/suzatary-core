//! A grant as the secret store keeps it, with the parts as [`Scopes`].

use suzatary_services::plugin::{self, RefreshToken};

use super::Scopes;

/// The store's line of a grant: its parts and its refresh token, read back only whole. The line is
/// the host's (`suzatary_services::plugin::KeptGrant`); this is the same grant with the parts of
/// [`super::Scope`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptGrant {
    /// The parts it holds; the mail always, since a grant without it is never kept.
    pub parts: Scopes,
    pub refresh: RefreshToken,
}

impl KeptGrant {
    #[must_use]
    pub fn print(&self) -> suzatary_base::capability::Secret {
        plugin::KeptGrant {
            parts: self
                .parts
                .iter()
                .map(|part| part.as_str().to_owned())
                .collect(),
            refresh: self.refresh.clone(),
        }
        .print()
    }

    /// `None` for text the box did not print.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let kept = plugin::KeptGrant::parse(text, super::auth_code().parts())?;
        Some(Self {
            parts: Scopes::named(kept.parts.iter().map(String::as_str))?,
            refresh: kept.refresh,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::google::Scope;

    /// Stored format: the line the box printed before the flow moved reads back, and prints as it
    /// was read.
    #[test]
    fn a_kept_grant_reads_back_as_printed() {
        let kept = KeptGrant {
            parts: Scopes::of([Scope::Mail]).expect("a part"),
            refresh: RefreshToken::parse("1//r").expect("a token"),
        };
        assert_eq!(kept.print().expose(), "mail 1//r");
        assert_eq!(KeptGrant::parse(kept.print().expose()), Some(kept));
        let both = KeptGrant {
            parts: Scopes::all(),
            refresh: RefreshToken::parse("1//r").expect("a token"),
        };
        assert_eq!(both.print().expose(), "mail,calendar 1//r");
        assert_eq!(KeptGrant::parse(both.print().expose()), Some(both));
        for text in ["1//r", "photos 1//r", "mail ", "mail,calendar 1// r"] {
            assert_eq!(KeptGrant::parse(text), None, "{text:?}");
        }
    }
}
