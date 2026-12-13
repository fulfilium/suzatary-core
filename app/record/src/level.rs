//! The level of a situation: a number in `[0, 1]` and the `Flat` term that holds it.

use prodrome_term::fpl;
use prodrome_term::term::{KernelF, Term, TermF};
use suzatary_base::refusal::Refusal;

/// A situation's level, 1 meaning nothing is wrong and 0 the worst state. Low is urgent, as
/// everywhere in this store. It is held as the term a level is written as.
#[derive(Debug, Clone, PartialEq)]
pub struct Level(Term);

impl Level {
    /// # Errors
    /// A number outside `[0, 1]`, or not a number.
    pub fn new(level: f64) -> Result<Level, Refusal> {
        fpl::mk_flat(level).map(Level).map_err(|_| {
            Refusal::bad_request(format!(
                "a level is a number from 0 to 1, where low is urgent, got {level}"
            ))
        })
    }

    /// The term the situation's record stores: `Flat(level)`.
    #[must_use]
    pub fn into_term(self) -> Term {
        self.0
    }

    /// Whether `term` is a bare level, which a person judged, and no measure or group.
    #[must_use]
    pub fn written_as(term: &Term) -> bool {
        matches!(term.out(), TermF::Kernel(KernelF::Flat { .. }))
    }

    /// A bare level in the words a person reads, as `70%`; none for a measure or a group.
    #[must_use]
    pub fn words(term: &Term) -> Option<String> {
        match term.out() {
            TermF::Kernel(KernelF::Flat { value }) => Some(format!("{:.0}%", value * 100.0)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Level;

    #[test]
    fn a_level_is_a_number_from_zero_to_one() {
        for level in [0.0, 0.35, 1.0] {
            assert!(Level::new(level).is_ok(), "{level}");
        }
        for level in [-0.01, 1.01, f64::NAN, f64::INFINITY] {
            assert!(Level::new(level).is_err(), "{level}");
        }
    }
}
