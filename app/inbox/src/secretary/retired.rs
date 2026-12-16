//! A stored act of a shape no build performs any more.

use prodrome_data::literal::codec::arm;
use prodrome_data::literal::{ProdromeError, Value};
use suzatary_base::refusal::Refusal;

/// The value of a sealed card, kept so that it reads and prints back as stored. Nothing acts on
/// it: a tap is refused and the card shows its sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Retired {
    stored: Value,
}

impl Retired {
    /// # Errors
    /// `stored` is not a call.
    pub fn of(stored: &Value) -> Result<Self, ProdromeError> {
        arm(stored)?;
        Ok(Self {
            stored: stored.clone(),
        })
    }

    #[must_use]
    pub fn to_value(&self) -> Value {
        self.stored.clone()
    }

    /// What a card of this kind says to the person, who can only dismiss it.
    pub const SENTENCE: &str = "The box no longer makes this kind of change. Dismiss it.";

    #[must_use]
    pub fn refusal() -> Refusal {
        Refusal::conflict("this card is of a kind the box no longer performs")
    }
}

impl serde::Serialize for Retired {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(Self::SENTENCE)
    }
}
