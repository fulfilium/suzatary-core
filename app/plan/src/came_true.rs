//! Moves checked against what happened. A move is a prediction: doing the action holds the
//! situation at or above a level (a gain) or at or below it (a cost), with a likelihood. Read
//! `after` days past the action's close, the store either holds a level written since, which the
//! move is judged by, or none, which leaves the move unknown.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::ops::Bound::{Excluded, Included};

use chrono::Duration;
use prodrome_data::event::TodoId;
use prodrome_data::instant::Instant;
use prodrome_data::moves::{Bound, Move};

use crate::ledger::Ledger;
use crate::tally::{Tally, Verdict};

/// How far below a gain's level, or above a cost's, a realized level may stand and still count as
/// the move come true. A level is written as a whole percent, and a person or the measuring job
/// rounds one, so a miss of five points is the judgement's own noise.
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

/// The gains and the costs of one situation.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Moved {
    pub gains: Tally,
    pub costs: Tally,
}

/// Every move of the window, by the situation it names.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CameTrue {
    pub situations: BTreeMap<TodoId, Moved>,
}

impl CameTrue {
    /// The moves of the actions of `ledger` closed in `window`, each read `window.after` days
    /// past its close.
    #[must_use]
    pub fn of(ledger: &Ledger, window: Window) -> CameTrue {
        let after = Duration::days(i64::from(window.after.get()));
        let mut read = CameTrue::default();
        for ((at, _), moves) in &ledger.closed {
            let Some(end) = at
                .checked_add_signed(after)
                .filter(|end| *end <= window.until)
            else {
                continue;
            };
            if *at <= window.from {
                continue;
            }
            for (situation, made) in moves {
                let realized = ledger
                    .levels
                    .get(situation)
                    .and_then(|written| written.range((Excluded(*at), Included(end))).next_back())
                    .map(|(_, level)| *level);
                let moved = read.situations.entry(situation.clone()).or_default();
                moved.judge(made, realized);
            }
        }
        read
    }

    /// The gains and the costs of every situation together.
    #[must_use]
    pub fn overall(&self) -> Moved {
        self.situations
            .values()
            .fold(Moved::default(), |all, moved| Moved {
                gains: all.gains + moved.gains,
                costs: all.costs + moved.costs,
            })
    }
}

impl Moved {
    /// Counts `made` as a gain or a cost, judged by the level `realized` after its close, if any
    /// was written.
    fn judge(&mut self, made: &Move, realized: Option<f64>) {
        let (level, came_true, tally): (_, fn(f64, f64) -> bool, _) = match made.bound {
            Bound::AtLeast { level } => (
                level.get(),
                |realized, level| realized >= level - BAND,
                &mut self.gains,
            ),
            Bound::AtMost { level } => (
                level.get(),
                |realized, level| realized <= level + BAND,
                &mut self.costs,
            ),
        };
        *tally = tally.with(
            realized.map_or(Verdict::Unknown, |realized| Verdict::Known {
                came_true: came_true(realized, level),
                gap: realized - level,
                likelihood: made.likelihood.get(),
            }),
        );
    }
}

impl Moved {
    /// The gains and the costs as one tally.
    #[must_use]
    pub fn pooled(&self) -> Tally {
        self.gains + self.costs
    }
}
