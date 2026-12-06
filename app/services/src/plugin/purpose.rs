//! What a grant is for: reading, sending, or both, and never nothing.

use suzatary_health::health::plugin::ManifestError;

/// A grant's purpose, as its manifest lists it: `["read"]`, `["send"]` or both words in either
/// order. A credential that both reads and sends (the Proton Bridge's password, Google's one
/// grant) declares both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Read,
    Send,
    ReadAndSend,
}

/// A use a door asks a grant for, named by a type so a door's signature says which it takes:
/// a session's sign-in takes an [`super::Admitted`] of [`Reads`], and a submission one of
/// [`Sends`].
pub trait Use {
    /// The word a manifest spells this use with.
    const WORD: &'static str;

    fn within(purpose: Purpose) -> bool;
}

/// Reading an account: listing, examining, searching and fetching its mail.
#[derive(Debug)]
pub enum Reads {}

/// Sending data out: submitting mail for delivery, or writing to a provider, as a calendar event.
#[derive(Debug)]
pub enum Sends {}

impl Use for Reads {
    const WORD: &'static str = "read";

    fn within(purpose: Purpose) -> bool {
        match purpose {
            Purpose::Read | Purpose::ReadAndSend => true,
            Purpose::Send => false,
        }
    }
}

impl Use for Sends {
    const WORD: &'static str = "send";

    fn within(purpose: Purpose) -> bool {
        match purpose {
            Purpose::Send | Purpose::ReadAndSend => true,
            Purpose::Read => false,
        }
    }
}

impl Purpose {
    /// The purpose the words list, for the grant or step named `of`.
    ///
    /// # Errors
    /// [`ManifestError::EmptyPurpose`] for no word; [`ManifestError::BadPurpose`] for a word
    /// other than `read` and `send`, or one of them twice.
    pub fn parse(of: &str, words: &[String]) -> Result<Self, ManifestError> {
        let (mut read, mut send) = (false, false);
        for word in words {
            let seen = match word.as_str() {
                Reads::WORD => &mut read,
                Sends::WORD => &mut send,
                _ => return Err(ManifestError::BadPurpose(word.clone())),
            };
            if std::mem::replace(seen, true) {
                return Err(ManifestError::BadPurpose(word.clone()));
            }
        }
        match (read, send) {
            (true, false) => Ok(Purpose::Read),
            (false, true) => Ok(Purpose::Send),
            (true, true) => Ok(Purpose::ReadAndSend),
            (false, false) => Err(ManifestError::EmptyPurpose(of.to_owned())),
        }
    }

    /// Whether it admits the use `U`.
    #[must_use]
    pub fn admits<U: Use>(self) -> bool {
        U::within(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(words: &[&str]) -> Result<Purpose, ManifestError> {
        let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
        Purpose::parse("PLUGIN_MAIL_READ", &words)
    }

    /// Each list means one purpose, and each purpose admits exactly the uses its words name.
    #[test]
    fn a_purpose_is_the_set_of_its_words() {
        for (words, purpose, reads, sends) in [
            (&["read"][..], Purpose::Read, true, false),
            (&["send"], Purpose::Send, false, true),
            (&["read", "send"], Purpose::ReadAndSend, true, true),
            (&["send", "read"], Purpose::ReadAndSend, true, true),
        ] {
            assert_eq!(parsed(words), Ok(purpose), "{words:?}");
            assert_eq!(purpose.admits::<Reads>(), reads, "{words:?}");
            assert_eq!(purpose.admits::<Sends>(), sends, "{words:?}");
        }
        assert_eq!(
            parsed(&[]),
            Err(ManifestError::EmptyPurpose("PLUGIN_MAIL_READ".to_owned()))
        );
        for bad in [&["write"][..], &["read", "read"], &["Read"]] {
            assert!(
                matches!(parsed(bad), Err(ManifestError::BadPurpose(_))),
                "{bad:?}"
            );
        }
    }
}
