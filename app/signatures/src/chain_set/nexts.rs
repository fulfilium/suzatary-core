//! What a chain's rows last showed of their next change, kept between folds.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use prodrome_data::instant::Instant;
use prodrome_fpl::observe::NextChange;

/// What is known of a row from the instant it was found until the instant it names. A fact holds
/// over that stretch of time for one reading of the set, so a fold inside it asks nothing.
#[derive(Debug, Clone, Copy)]
pub(super) enum Fact {
    /// The row's next change, which is never late and for a bound possibly early (SPEC §1).
    Moves(NextChange),
    /// The term in force is off the exact fragment, so only a bound is known of it.
    Loose,
}

#[derive(Debug, Default)]
pub(super) struct Nexts(Mutex<Kept>);

#[derive(Debug, Default)]
pub(super) struct Kept {
    /// The readings of the set the facts were found against.
    witness: Vec<u64>,
    facts: BTreeMap<String, (Instant, Option<Instant>, Fact)>,
}

impl Nexts {
    /// The facts for the set whose readings are `witness`; a set of other readings than the one
    /// that found them drops them. A request holds the lock for its whole fold, so requests that
    /// come together find each fact once.
    pub(super) fn lock(&self, witness: &[u64]) -> MutexGuard<'_, Kept> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.witness != witness {
            kept.witness = witness.to_vec();
            kept.facts.clear();
        }
        kept
    }
}

impl Kept {
    /// The fact kept for `row` that holds at `now`.
    pub(super) fn holding(&self, row: &str, now: Instant) -> Option<Fact> {
        let (found, until, fact) = self.facts.get(row)?;
        (*found <= now && until.is_none_or(|until| now < until)).then_some(*fact)
    }

    /// Keep `fact` for `row` from `now` until `until`, for ever where `None`.
    pub(super) fn keep(&mut self, row: &str, now: Instant, until: Option<Instant>, fact: Fact) {
        self.facts.insert(row.to_owned(), (now, until, fact));
    }
}
