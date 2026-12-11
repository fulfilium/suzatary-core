use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

/// A fraction of a whole, always in [0, 1]. It is made once, where a number enters from the host.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, TS)]
#[ts(type = "number")]
pub struct Share(f64);

impl Share {
    pub const EMPTY: Share = Share(0.0);

    /// The nearest share to `x`; a number that is no number (a division of nothing by nothing) is empty.
    #[must_use]
    pub fn clamped(x: f64) -> Share {
        if x.is_nan() {
            Share::EMPTY
        } else {
            Share(x.clamp(0.0, 1.0))
        }
    }

    #[must_use]
    pub fn get(self) -> f64 {
        self.0
    }
}

impl<'de> Deserialize<'de> for Share {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Share, D::Error> {
        f64::deserialize(d).map(Share::clamped)
    }
}
