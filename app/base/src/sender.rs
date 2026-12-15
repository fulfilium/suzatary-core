//! A Firebase project's number.

/// A Firebase project's number, which Play Services registers a phone against. It names who may
/// send to the phone and is not a secret: only the service account's key can send.
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Deserialize, serde::Serialize,
)]
#[serde(try_from = "String", into = "String")]
pub struct Sender(String);

impl Sender {
    /// The longest number accepted; Firebase's are twelve digits.
    const MOST: usize = 20;

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Sender {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        if (1..=Self::MOST).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit()) {
            Ok(Self(text))
        } else {
            Err(format!(
                "{} is no Firebase sender: a sender is the project's number, 1 to {} digits",
                crate::refusal::shown(&text),
                Self::MOST
            ))
        }
    }
}

impl From<Sender> for String {
    fn from(sender: Sender) -> Self {
        sender.0
    }
}

#[cfg(test)]
mod tests {
    use super::Sender;

    #[test]
    fn only_a_number_of_at_most_twenty_digits_is_a_sender() {
        assert!(Sender::try_from("100000000000".to_owned()).is_ok());
        for refused in ["", "12a", "+1000", &"1".repeat(21)] {
            assert!(Sender::try_from(refused.to_owned()).is_err(), "{refused:?}");
        }
    }
}
