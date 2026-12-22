//! What a set of claims came to: how many were known, how many of those came true, how many were
//! unknown, and how far the realized levels stood from the claimed ones.

use std::ops::Add;

/// One claim read against what the store held after its action closed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Verdict {
    /// No judgment of the goal was written in the interval, so the claim is neither true nor
    /// false.
    Unknown,
    Known {
        came_true: bool,
        /// The realized level minus the claimed one.
        gap: f64,
    },
}

/// The claims of one goal, counted.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Tally {
    pub known: usize,
    pub came_true: usize,
    pub unknown: usize,
    gap: f64,
}

impl Tally {
    #[must_use]
    pub fn with(mut self, verdict: Verdict) -> Tally {
        match verdict {
            Verdict::Unknown => self.unknown += 1,
            Verdict::Known { came_true, gap } => {
                self.known += 1;
                self.came_true += usize::from(came_true);
                self.gap += gap;
            }
        }
        self
    }

    /// The share of the known claims that came true; none where none is known.
    #[must_use]
    pub fn share(&self) -> Option<f64> {
        (self.known > 0).then(|| ratio(self.came_true, self.known))
    }

    /// The mean of realized minus claimed level over the known claims.
    #[must_use]
    pub fn mean_gap(&self) -> Option<f64> {
        (self.known > 0).then(|| self.gap / count(self.known))
    }
}

impl Add for Tally {
    type Output = Tally;

    fn add(self, other: Tally) -> Tally {
        Tally {
            known: self.known + other.known,
            came_true: self.came_true + other.came_true,
            unknown: self.unknown + other.unknown,
            gap: self.gap + other.gap,
        }
    }
}

#[expect(clippy::cast_precision_loss, reason = "a count far below 2^53")]
pub(crate) fn count(n: usize) -> f64 {
    n as f64
}

fn ratio(part: usize, whole: usize) -> f64 {
    count(part) / count(whole)
}
