//! What the owner asked of a card by tapping it: perform it, say no, or drop its coding session.
//!
//! A tap is a change of the inbox that rests on the heads of the proposal the page drew, so the
//! signature covers the card that was shown. It carries no outcome: an outcome is a response the
//! box writes.

use prodrome_data::literal::codec::{Constructor, Fields};
use prodrome_data::literal::{ProdromeError, Value};
use prodrome_data::sign::{PublicKey, Signature};

use prodrome_data::literal::codec::Literal as _;

use crate::secretary::sealed_value::SealedValue;

/// Stored after an event's head.
pub(crate) const TAPPED: Constructor = ("Tapped", &["note", "always"]);
pub(crate) const TAPPED_DISMISS: Constructor = ("TappedDismiss", &["reason"]);
pub(crate) const TAPPED_DROP: Constructor = ("TappedDrop", &["reason"]);
pub(crate) const TAPPED_CHECKED: Constructor = ("TappedChecked", &[]);
pub(crate) const TAPPED_VALUE: Constructor = ("TappedValue", &["note", "sealed"]);
pub(crate) const TAPPED_ENDORSED: Constructor = ("TappedEndorsed", &["note", "key", "signature"]);
pub(crate) const TAPPED_FIX: Constructor = ("TappedFix", &[]);

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum TapAnswer {
    /// Perform the card.
    Perform {
        /// The owner's words for the act, `""` for none.
        note: String,
        /// Whether the owner wants the box to do the same unasked next time.
        always: bool,
    },
    /// Perform a card that asks for a value, with the value the owner typed, sealed to the card.
    Value {
        note: String,
        #[serde(with = "as_text")]
        sealed: SealedValue,
    },
    /// Perform a device card, vouched for by a device the box already trusts.
    Endorse {
        note: String,
        #[serde(with = "as_text")]
        key: PublicKey,
        #[serde(with = "as_text")]
        signature: Signature,
    },
    /// Connect what the card's last try lacked, then try the card again.
    Fix,
    /// Say no, in the owner's words.
    Dismiss { reason: String },
    /// End the card's coding session, in the owner's words.
    Drop { reason: String },
    /// Say that Sent was checked for a send that may have gone, which is never sent again.
    Check,
}

/// A type that prints as a string and reads back from one, as serde's `with`.
mod as_text {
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

    pub fn serialize<T: Text, S: Serializer>(value: &T, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&value.print())
    }

    pub fn deserialize<'de, T: Text, D: Deserializer<'de>>(from: D) -> Result<T, D::Error> {
        T::read(String::deserialize(from)?).map_err(serde::de::Error::custom)
    }
}

impl TapAnswer {
    pub(crate) fn body(&self) -> (Constructor, Vec<Value>) {
        match self {
            TapAnswer::Perform { note, always } => {
                (TAPPED, vec![note.to_value(), always.to_value()])
            }
            TapAnswer::Value { note, sealed } => {
                (TAPPED_VALUE, vec![note.to_value(), sealed.to_value()])
            }
            TapAnswer::Endorse {
                note,
                key,
                signature,
            } => (
                TAPPED_ENDORSED,
                vec![
                    note.to_value(),
                    key.to_string().to_value(),
                    signature.to_string().to_value(),
                ],
            ),
            TapAnswer::Fix => (TAPPED_FIX, Vec::new()),
            TapAnswer::Dismiss { reason } => (TAPPED_DISMISS, vec![reason.to_value()]),
            TapAnswer::Drop { reason } => (TAPPED_DROP, vec![reason.to_value()]),
            TapAnswer::Check => (TAPPED_CHECKED, Vec::new()),
        }
    }

    /// The answer one of the `TAPPED` constructors says.
    pub(crate) fn of_fields(fields: Fields<'_>) -> Result<Self, ProdromeError> {
        match fields.name() {
            "Tapped" => Ok(TapAnswer::Perform {
                note: fields.get("note")?,
                always: fields.get("always")?,
            }),
            "TappedValue" => Ok(TapAnswer::Value {
                note: fields.get("note")?,
                sealed: fields.get("sealed")?,
            }),
            "TappedEndorsed" => Ok(TapAnswer::Endorse {
                note: fields.get("note")?,
                key: PublicKey::new(fields.get::<String>("key")?)?,
                signature: Signature::new(fields.get::<String>("signature")?)?,
            }),
            "TappedFix" => Ok(TapAnswer::Fix),
            "TappedDismiss" => Ok(TapAnswer::Dismiss {
                reason: fields.get("reason")?,
            }),
            "TappedChecked" => Ok(TapAnswer::Check),
            "TappedDrop" => Ok(TapAnswer::Drop {
                reason: fields.get("reason")?,
            }),
            other => Err(prodrome_data::literal::codec::no_arm("TapAnswer", other)),
        }
    }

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
