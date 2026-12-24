//! A type of another crate that is stored as its text, as the `with` of serde's derive and of
//! `Literal`'s.

use std::fmt::Display;

use prodrome_data::event::Actor;
use prodrome_data::literal::codec::Literal as _;
use prodrome_data::literal::{ProdromeError, Value};
use prodrome_data::sign::{PublicKey, Signature};
use serde::{Deserialize as _, Deserializer, Serializer};

/// `read(print(x)) == Ok(x)`.
pub trait Text: Sized {
    fn print(&self) -> String;
    fn read(text: String) -> Result<Self, String>;
}

macro_rules! text {
    ($($ty:ty),+) => {$(
        impl Text for $ty {
            fn print(&self) -> String {
                self.as_str().to_owned()
            }
            fn read(text: String) -> Result<Self, String> {
                Self::new(text).map_err(|e| e.to_string())
            }
        }
    )+};
}

text!(Actor, PublicKey, Signature);

pub fn to_value<T: Text>(value: &T) -> Value {
    Value::str(value.print())
}

pub fn from_field<T: Text>(value: Value, context: &dyn Display) -> Result<T, ProdromeError> {
    T::read(String::from_field(value, context)?).map_err(ProdromeError::invalid)
}

pub fn serialize<T: Text, S: Serializer>(value: &T, to: S) -> Result<S::Ok, S::Error> {
    to.serialize_str(&value.print())
}

pub fn deserialize<'de, T: Text, D: Deserializer<'de>>(from: D) -> Result<T, D::Error> {
    T::read(String::deserialize(from)?).map_err(serde::de::Error::custom)
}
