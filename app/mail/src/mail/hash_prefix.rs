//! A canonical content hash named by a prefix of it, as a model and a `source.hash` name one.

/// A canonical-hash prefix, `[0-9a-f]{6,64}`; a mixed-case id is a notmuch id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HashPrefix(String);

impl HashPrefix {
    /// `id` as a hash prefix, or `None` when it is not one.
    #[must_use]
    pub fn parse(id: &str) -> Option<Self> {
        ((super::MIN_SOURCE_PREFIX..=64).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f')))
        .then(|| Self(id.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn resolve<T>(&self, entries: impl IntoIterator<Item = (String, T)>) -> Resolved<T> {
        let mut matches: Vec<(String, T)> = entries
            .into_iter()
            .filter(|(hash, _)| hash.starts_with(&self.0))
            .collect();
        match matches.len() {
            0 => Resolved::Unlisted,
            1 => {
                let (hash, value) = matches.remove(0);
                Resolved::One(hash, value)
            }
            _ => {
                let mut hashes: Vec<String> = matches.into_iter().map(|(hash, _)| hash).collect();
                hashes.sort();
                Resolved::Ambiguous(Ambiguous {
                    prefix: self.0.clone(),
                    matches: hashes,
                })
            }
        }
    }
}

/// What a [`HashPrefix`] names among the hashes a box holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved<T> {
    Unlisted,
    /// One does: the full hash, and what is held under it.
    One(String, T),
    Ambiguous(Ambiguous),
}

/// A hash prefix matched more than one message; it names the matches, since "use more
/// characters" alone is a dead end.
#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
#[error(
    "hash prefix {prefix:?} matches {} messages ({}) — use more characters",
    matches.len(),
    matches.iter().map(|h| suzatary_base::spelling::shorten(h, 12).to_owned()).collect::<Vec<_>>().join(", ")
)]
pub struct Ambiguous {
    pub prefix: String,
    /// Every hash it matched, sorted.
    pub matches: Vec<String>,
}

impl From<&suzatary_base::reference::MailHash> for HashPrefix {
    fn from(hash: &suzatary_base::reference::MailHash) -> Self {
        Self(hash.as_str().to_owned())
    }
}
