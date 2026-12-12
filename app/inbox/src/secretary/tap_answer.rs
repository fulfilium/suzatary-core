//! What the owner asked of a card by tapping it: perform it, say no, or drop its coding session.
//!
//! A tap is a change of the inbox that rests on the heads of the proposal the page drew, so the
//! signature covers the card that was shown. It carries no outcome: an outcome is a response the
//! box writes.

use prodrome_data::literal::codec::Literal;
use prodrome_data::sign::{PublicKey, Signature};

use crate::secretary::sealed_value::SealedValue;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, Literal)]
#[serde(tag = "type", deny_unknown_fields)]
#[literal(crate = prodrome_data)]
pub enum TapAnswer {
    /// Perform the card.
    #[literal(rename = "Tapped")]
    Perform {
        /// The owner's words for the act, `""` for none.
        note: String,
        /// Whether the owner wants the box to do the same unasked next time.
        always: bool,
    },
    /// Say no, in the owner's words.
    #[literal(rename = "TappedDismiss")]
    Dismiss { reason: String },
    /// End the card's coding session, in the owner's words.
    #[literal(rename = "TappedDrop")]
    Drop { reason: String },
    /// Say that Sent was checked for a send that may have gone, which is never sent again.
    #[literal(rename = "TappedChecked")]
    Check,
    /// Perform a card that asks for a value, with the value the owner typed, sealed to the card.
    #[literal(rename = "TappedValue")]
    Value {
        note: String,
        #[serde(with = "as_text")]
        sealed: SealedValue,
    },
    /// Perform a device card, vouched for by a device the box already trusts.
    #[literal(rename = "TappedEndorsed")]
    Endorse {
        note: String,
        #[serde(with = "as_text")]
        #[literal(with = as_text)]
        key: PublicKey,
        #[serde(with = "as_text")]
        #[literal(with = as_text)]
        signature: Signature,
    },
    /// Connect what the card's last try lacked, then try the card again.
    #[literal(rename = "TappedFix")]
    Fix,
}

/// A type that prints as a string and reads back from one, as serde's `with` and the literal's.
mod as_text {
    use std::fmt::Display;

    use prodrome_data::literal::codec::Literal as _;
    use prodrome_data::literal::{ProdromeError, Value};
    use serde::{Deserialize as _, Deserializer, Serializer};

    pub trait Text: Sized {
        fn print(&self) -> String;
        fn read(text: String) -> Result<Self, String>;
    }

    impl Text for super::SealedValue {
        fn print(&self) -> String {
            self.print()
        }
        fn read(text: String) -> Result<Self, String> {
            Self::try_from(text).map_err(|e| e.to_string())
        }
    }

    impl Text for super::PublicKey {
        fn print(&self) -> String {
            self.as_str().to_owned()
        }
        fn read(text: String) -> Result<Self, String> {
            Self::new(text).map_err(|e| e.to_string())
        }
    }

    impl Text for super::Signature {
        fn print(&self) -> String {
            self.as_str().to_owned()
        }
        fn read(text: String) -> Result<Self, String> {
            Self::new(text).map_err(|e| e.to_string())
        }
    }

    pub fn to_value<T: Text>(value: &T) -> Value {
        Value::str(value.print())
    }

    pub fn from_field<T: Text>(value: &Value, context: &dyn Display) -> Result<T, ProdromeError> {
        T::read(String::from_field(value, context)?).map_err(ProdromeError::invalid)
    }

    pub fn serialize<T: Text, S: Serializer>(value: &T, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&value.print())
    }

    pub fn deserialize<'de, T: Text, D: Deserializer<'de>>(from: D) -> Result<T, D::Error> {
        T::read(String::deserialize(from)?).map_err(serde::de::Error::custom)
    }
}

impl TapAnswer {
    /// Whether the tap asks the box to perform the card, which only a device the owner holds may
    /// ask of a card that sends mail.
    #[must_use]
    pub fn performs(&self) -> bool {
        match self {
            TapAnswer::Perform { .. }
            | TapAnswer::Value { .. }
            | TapAnswer::Endorse { .. }
            | TapAnswer::Fix => true,
            TapAnswer::Dismiss { .. } | TapAnswer::Drop { .. } | TapAnswer::Check => false,
        }
    }
}
