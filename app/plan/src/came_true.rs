//! Links checked against what happened. A link is a prediction: once the todo is done, its goal
//! stands at a level. The claim is the goal's level just after the completion, by the plan. The
//! answer is the goal's level at its next judgment, where one is written within `after` days.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::ops::Bound::{Excluded, Included};

use chrono::Duration;
use prodrome_data::event::TodoId;
use prodrome_data::instant::Instant;

use crate::ledger::Ledger;
use crate::tally::{Tally, Verdict};

/// How far below the claimed level a realized one may stand and still count as the claim come
/// true. A level is written as a whole percent, and a person or the measuring job rounds one, so a
/// miss of five points is the judgement's own noise.
pub const BAND: f64 = 0.05;

/// The days a replay reads after a close when none is asked: a week, the cadence of a review.
pub const DEFAULT_AFTER: NonZeroU32 = NonZeroU32::new(7).expect("seven is above none");

/// The closes read and how long after each. Only an action whose `after` days have all passed by
/// `until` is read, so a level written after `until` is never looked at.
#[derive(Debug, Clone, Copy)]
pub struct Window {
    /// Exclusive.
    pub from: Instant,
    pub until: Instant,
    pub after: NonZeroU32,
}

/// Every claim of the window, by the goal it names.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CameTrue {
    pub situations: BTreeMap<TodoId, Tally>,
}

impl CameTrue {
    /// The claims of the actions of `ledger` closed in `window`, each read `window.after` days
    /// past its close.
    #[must_use]
    pub fn of(ledger: &Ledger, window: Window) -> CameTrue {
        let after = Duration::days(i64::from(window.after.get()));
        let mut read = CameTrue::default();
        for ((at, _), claims) in &ledger.closed {
            let Some(end) = at
                .checked_add_signed(after)
                .filter(|end| *end <= window.until)
            else {
                continue;
            };
            if *at <= window.from {
                continue;
            }
            for (goal, claimed) in claims {
                let answer = ledger
                    .levels
                    .get(goal)
                    .and_then(|judged| judged.range((Excluded(*at), Included(end))).next());
                let verdict = answer.map_or(Verdict::Unknown, |(_, realized)| Verdict::Known {
                    came_true: *realized >= claimed - BAND,
                    gap: realized - claimed,
                });
                let tally = read.situations.entry(goal.clone()).or_default();
                *tally = tally.with(verdict);
            }
        }
        read
    }

    /// The claims of every goal together.
    #[must_use]
    pub fn overall(&self) -> Tally {
        self.situations
            .values()
            .fold(Tally::default(), |all, tally| all + *tally)
    }
}
