//! The `priority` slot of a reprice card: a situation's level.

use prodrome_data::literal::codec::{Fields, Literal, arm, record};
use prodrome_data::literal::{ProdromeError, Value};
use serde::{Deserialize, Serialize};
use suzatary_record::todo::price::FLAT_PRICE;

/// What a reprice card holds. A card stores a level spelled as the flat price it once was, a whole
/// percentage. A card written when a todo still had a price of its own holds some other price: it
/// still reads, and a tap refuses it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "how", rename_all = "lowercase")]
pub enum Repriced {
    #[serde(rename = "flat")]
    Level { percent: u32 },
    #[serde(other)]
    Retired,
}

impl Literal for Repriced {
    fn to_value(&self) -> Value {
        match self {
            Repriced::Level { percent } => record(FLAT_PRICE, vec![percent.to_value()]),
            Repriced::Retired => Value::None,
        }
    }

    fn from_value(value: &Value) -> Result<Self, ProdromeError> {
        if matches!(value, Value::None) {
            return Ok(Repriced::Retired);
        }
        Ok(match arm(value)? {
            "FlatPrice" => Repriced::Level {
                percent: Fields::of(value, FLAT_PRICE)?.get("percent")?,
            },
            _ => Repriced::Retired,
        })
    }
}
