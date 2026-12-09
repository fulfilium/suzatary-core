use prodrome_data::literal::ProdromeError;

/// A stored secret as a page names it: the 16 hex digits `Settable::handle` prints, since a
/// secret's name reaches no page.
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, prodrome_data::literal::codec::Literal,
)]
#[literal(crate = prodrome_data, new = SecretHandle::shaped)]
pub struct SecretHandle(String);

impl SecretHandle {
    pub fn new(text: &str) -> Result<Self, ProdromeError> {
        Self::shaped(text.to_owned())
    }

    fn shaped(text: String) -> Result<Self, ProdromeError> {
        if text.len() == 16 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            Ok(Self(text))
        } else {
            Err(ProdromeError::invalid(
                "a secret's handle is 16 lower-case hex digits",
            ))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
