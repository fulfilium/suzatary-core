//! The level of a situation: a number in `[0, 1]`, held as a `Flat` term.

use std::collections::BTreeSet;

use prodrome_term::fpl;
use prodrome_term::term::{KernelF, Term, TermF};
use prodrome_todo::group::Group;
use suzatary_base::refusal::{Refusal, shown};

/// A situation's level, 1 meaning nothing is wrong and 0 the worst state. Low is urgent, as
/// everywhere in this store.
#[derive(Debug, Clone, PartialEq)]
pub struct Level {
    flat: Term,
}

impl Level {
    /// # Errors
    /// A number outside `[0, 1]`, or not a number.
    pub fn new(level: f64) -> Result<Level, Refusal> {
        fpl::mk_flat(level).map(|flat| Level { flat }).map_err(|_| {
            Refusal::bad_request(format!(
                "a level is a number from 0 to 1, where low is urgent, got {level}"
            ))
        })
    }

    /// The spec of `situation` at this level. `held` is each candidate of its spec in force.
    ///
    /// # Errors
    /// A candidate that is made of other todos, whose levels are read and not set.
    pub fn over(&self, situation: &str, held: &[Term]) -> Result<Term, Refusal> {
        for term in held {
            let parts = match Group::of_term(term) {
                Some(group) => group.rule(),
                None => Vec::from_iter(refs(term)).join(", "),
            };
            if !parts.is_empty() {
                return Err(Refusal::conflict(format!(
                    "{} is made of {parts} and has no judged level to set",
                    shown(situation)
                )));
            }
        }
        Ok(self.flat.clone())
    }

    /// The level a person judged in `term`.
    fn judged(term: &Term) -> Option<f64> {
        match term.out() {
            TermF::Kernel(KernelF::Flat { value }) => Some(*value),
            _ => None,
        }
    }

    /// The judged level in the words a person reads, as `70%`.
    #[must_use]
    pub fn words(term: &Term) -> Option<String> {
        Level::judged(term).map(|level| format!("{:.0}%", level * 100.0))
    }
}

/// The todos of its own store that `term` names.
#[must_use]
pub fn refs(term: &Term) -> BTreeSet<&str> {
    let mut out = BTreeSet::new();
    if let TermF::Ref {
        store: None,
        entity,
    } = term.out()
    {
        out.insert(entity.as_str());
    }
    for child in term.out().children() {
        out.extend(refs(child));
    }
    out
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
