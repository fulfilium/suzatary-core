//! A stored act of a shape no build performs any more.

use prodrome_data::literal::codec::arm;
use prodrome_data::literal::{ProdromeError, Value};
use suzatary_base::refusal::Refusal;

/// The value of a sealed card, kept so that it reads and prints back as stored. Nothing acts on
/// it: a tap is refused and the card shows its sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Retired {
    kind: String,
    stored: Value,
}

impl Retired {
    /// # Errors
    /// `stored` is not a call.
    pub fn of(stored: &Value) -> Result<Self, ProdromeError> {
        Ok(Self {
            kind: arm(stored)?.to_owned(),
            stored: stored.clone(),
        })
    }

    #[must_use]
    pub fn to_value(&self) -> Value {
        self.stored.clone()
    }

    #[must_use]
    pub fn sentence(&self) -> String {
        format!(
            "a retired card of the kind {}, which the box no longer performs",
            self.kind
        )
    }

    #[must_use]
    pub fn refusal() -> Refusal {
        Refusal::conflict("this card is of a kind the box no longer performs")
    }
}

impl serde::Serialize for Retired {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&self.sentence())
    }
}
