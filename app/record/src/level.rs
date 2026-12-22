//! The level of a situation: a number in `[0, 1]`, held as a `Flat` term, or as the judged row of
//! a group when the situation has links.

use prodrome_term::fpl;
use prodrome_term::term::{KernelF, Term, TermF};
use prodrome_todo::group::Group;
use suzatary_base::refusal::{Refusal, shown};
use suzatary_base::tree::refs;

/// A situation's level, 1 meaning nothing is wrong and 0 the worst state. Low is urgent, as
/// everywhere in this store.
#[derive(Debug, Clone, PartialEq)]
pub struct Level {
    value: f64,
    flat: Term,
}

impl Level {
    /// # Errors
    /// A number outside `[0, 1]`, or not a number.
    pub fn new(level: f64) -> Result<Level, Refusal> {
        fpl::mk_flat(level)
            .map(|flat| Level { value: level, flat })
            .map_err(|_| {
                Refusal::bad_request(format!(
                    "a level is a number from 0 to 1, where low is urgent, got {level}"
                ))
            })
    }

    /// The spec of `situation` at this level. `held` is each candidate of its spec in force: a
    /// group among them keeps its members and exponent, and with no group the spec is flat.
    ///
    /// # Errors
    /// A candidate that names other todos and holds no judged level, or candidates that hold
    /// different members or exponents.
    pub fn over(&self, situation: &str, held: &[Term]) -> Result<Term, Refusal> {
        let made_of = |parts: String| {
            Refusal::conflict(format!(
                "{} is made of {parts} and has no judged level to set",
                shown(situation)
            ))
        };
        let mut judged = Vec::new();
        for term in held {
            let Some(group) = Group::of_term(term) else {
                let parts = Vec::from_iter(refs(term));
                if parts.is_empty() {
                    continue;
                }
                return Err(made_of(parts.join(", ")));
            };
            if group.judged().is_none() {
                return Err(made_of(group.rule()));
            }
            let term = group
                .judging(self.value)
                .map_err(|failed| Refusal::internal(failed.to_string()))?
                .term()
                .clone();
            if !judged.contains(&term) {
                judged.push(term);
            }
        }
        if judged.len() > 1 {
            return Err(Refusal::conflict(format!(
                "{} holds two sets of links written apart, and a level would drop one of them",
                shown(situation)
            )));
        }
        Ok(judged.pop().unwrap_or_else(|| self.flat.clone()))
    }

    /// The level a person judged in `term`: a bare level, or the judged row of a group.
    #[must_use]
    pub fn judged(term: &Term) -> Option<f64> {
        match term.out() {
            TermF::Kernel(KernelF::Flat { value }) => Some(*value),
            _ => Group::of_term(term)?
                .judged()
                .map(prodrome_data::level::Level::get),
        }
    }

    /// The judged level in the words a person reads, as `70%`.
    #[must_use]
    pub fn words(term: &Term) -> Option<String> {
        Level::judged(term).map(|level| format!("{:.0}%", level * 100.0))
    }
}

#[cfg(test)]
mod tests {
    use prodrome_data::event::TodoId;
    use prodrome_todo::group::{Edge, Group};
    use proptest::prelude::*;

    use super::Level;

    proptest! {
        /// A level set on a goal keeps its members and exponent, and is the level read back.
        #[test]
        fn a_level_keeps_the_links_of_a_goal(
            members in prop::collection::btree_set("[a-z]{1,8}", 0..5),
            exponent in -32.0..=0.0_f64,
            before in 0.0..=1.0_f64,
            after in 0.0..=1.0_f64,
        ) {
            let edges = members
                .iter()
                .map(|member| Edge::to(TodoId::new(member).expect("an id")))
                .collect();
            let goal = Group::of_judged(exponent, before)
                .and_then(|group| group.with(edges))
                .expect("a group");
            let level = Level::new(after).expect("a level");
            let term = level.over("goal", std::slice::from_ref(goal.term())).expect("set");
            let set = Group::of_term(&term).expect("still a group");
            prop_assert_eq!(set.edges(), goal.edges());
            prop_assert!(set.exponent().total_cmp(&goal.exponent()).is_eq());
            prop_assert_eq!(Level::judged(&term), Some(after));
        }
    }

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
