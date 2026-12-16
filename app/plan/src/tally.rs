//! What a set of moves came to: how many were known, how many of those came true, how many were
//! unknown, and how far the realized levels stood from the predicted ones.

use std::ops::Add;

/// One move read against what the store held after its action closed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Verdict {
    /// No level of the situation was written in the interval, so the move is neither true nor
    /// false.
    Unknown,
    Known {
        came_true: bool,
        /// The realized level minus the predicted one.
        gap: f64,
        /// The move's likelihood, the weight of its gap.
        likelihood: f64,
    },
}

/// The moves of one situation and direction, counted.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Tally {
    pub known: usize,
    pub came_true: usize,
    pub unknown: usize,
    gap: f64,
    weighted_gap: f64,
    weight: f64,
    miss: f64,
}

impl Tally {
    #[must_use]
    pub fn with(mut self, verdict: Verdict) -> Tally {
        match verdict {
            Verdict::Unknown => self.unknown += 1,
            Verdict::Known {
                came_true,
                gap,
                likelihood,
            } => {
                self.known += 1;
                self.came_true += usize::from(came_true);
                self.gap += gap;
                self.weighted_gap += likelihood * gap;
                self.weight += likelihood;
                self.miss += (likelihood - f64::from(u8::from(came_true))).powi(2);
            }
        }
        self
    }

    /// The share of the known moves that came true; none where none is known.
    #[must_use]
    pub fn share(&self) -> Option<f64> {
        (self.known > 0).then(|| ratio(self.came_true, self.known))
    }

    /// The mean of realized minus predicted level over the known moves.
    #[must_use]
    pub fn mean_gap(&self) -> Option<f64> {
        (self.known > 0).then(|| self.gap / count(self.known))
    }

    /// The mean of (likelihood - came true)^2 over the known moves, a Brier number.
    #[must_use]
    pub fn brier(&self) -> Option<f64> {
        (self.known > 0).then(|| self.miss / count(self.known))
    }

    /// The same mean, each gap weighted by its move's likelihood.
    #[must_use]
    pub fn weighted_gap(&self) -> Option<f64> {
        (self.weight > 0.0).then(|| self.weighted_gap / self.weight)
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
            weighted_gap: self.weighted_gap + other.weighted_gap,
            weight: self.weight + other.weight,
            miss: self.miss + other.miss,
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
