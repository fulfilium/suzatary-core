//! A todo's thirty days around an instant: the core's knots over fifteen days either side of
//! now, cut to the numbered run through now, and the sentence a reader hears for them.
//!
//! A knot that reads `∅` has no number, and the line is never drawn across one: a `∅` before now
//! (a todo not yet priced) starts the run again after it, and a `∅` from now on ends the run there.

use chrono::{DateTime, NaiveDateTime};
use prodrome_json::FromJson;
use serde::Serialize;
use ts_rs::TS;

const HOUR: f64 = 3600.0;
const DAY: f64 = 24.0 * HOUR;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Band {
    /// Below 0.5, or a todo that does not link or is on a loop, which is a problem to fix.
    Problem,
    /// 0.5 to below 0.7.
    Watch,
    /// 0.7 and up.
    Fine,
    /// `∅`, a todo with no function: neither problem nor fine, and after every priced band.
    Unpriced,
}

impl Band {
    #[must_use]
    pub fn of(value: Option<f64>) -> Band {
        match value {
            None => Band::Unpriced,
            Some(value) if value >= 0.7 => Band::Fine,
            Some(value) if value >= 0.5 => Band::Watch,
            Some(_) => Band::Problem,
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Band::Problem => "Problem",
            Band::Watch => "Watch",
            Band::Fine => "Fine",
            Band::Unpriced => "Unpriced",
        }
    }
}

/// What the core says of a todo's thirty days.
#[derive(Debug, Clone, PartialEq, Serialize, FromJson, TS)]
#[serde(tag = "type")]
pub enum Thirty {
    /// No object the tab holds names the todo: the replica has not taken it yet.
    Unheld,
    /// Held, with no number from now on.
    Nothing,
    Drawn {
        drawn: Drawn,
    },
}

/// The run through now: the samples before it, now's own (the first from now on) and those
/// after, and the sentence that says the value now, its band and the next band it crosses into.
#[derive(Debug, Clone, PartialEq, Serialize, FromJson, TS)]
#[ts(rename = "CurveDrawn")]
pub struct Drawn {
    window: Window,
    past: Vec<Sample>,
    now: Sample,
    after: Vec<Sample>,
    label: String,
}

/// What the thirty days of a todo's page draw: its own fulfillment, and the lines of the goals it
/// works for.
#[derive(Debug, Clone, PartialEq, Serialize, FromJson, TS)]
pub struct Days {
    /// The todo's events it was read from, in causal order, by hash; as an entry's `stream`.
    pub stream: Vec<String>,
    pub own: Thirty,
    pub goals: Vec<Goal>,
}

/// A goal whose level changes in the fifteen days ahead.
#[derive(Debug, Clone, PartialEq, Serialize, FromJson, TS)]
#[ts(rename = "CurveGoal")]
pub struct Goal {
    pub goal: String,
    pub fork: Fork,
}

/// The level of a goal with one past and two ways on from now: the todo left alone, and the todo
/// done now.
#[derive(Debug, Clone, PartialEq, Serialize, FromJson, TS)]
#[ts(rename = "CurveFork")]
pub struct Fork {
    left: Drawn,
    /// From now on.
    done: Vec<Sample>,
}

/// The smallest change of a level that its line shows: one of the whole percents beside it.
const SEEN: f64 = 0.01;

impl Fork {
    /// The two lines, `None` where both stay level from now on, because then the numbers now say
    /// it all, or where one has no number.
    #[must_use]
    pub fn of(left: Thirty, done: Thirty) -> Option<Fork> {
        let (Thirty::Drawn { drawn: mut left }, Thirty::Drawn { drawn: done }) = (left, done)
        else {
            return None;
        };
        let done: Vec<Sample> = std::iter::once(done.now).chain(done.after).collect();
        let moves = |now: Sample, after: &[Sample]| {
            after.iter().any(|sample| (sample.v - now.v).abs() >= SEEN)
        };
        if !moves(left.now, &left.after) && !moves(done[0], &done) {
            return None;
        }
        let ends = |line: &[Sample], now: Sample| {
            let end = line.last().copied().unwrap_or(now);
            format!(
                "{:.0}% now and {:.0}% in {}",
                now.v * 100.0,
                end.v * 100.0,
                span_words(end.t - now.t)
            )
        };
        left.label = format!(
            "If you do it, {}. If you don't, {}.",
            ends(&done, done[0]),
            ends(&left.after, left.now)
        );
        Some(Fork { left, done })
    }
}

/// Epoch seconds, `from <= now <= to`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, FromJson, TS)]
#[ts(rename = "CurveWindow")]
pub struct Window {
    from: f64,
    now: f64,
    to: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, FromJson, TS)]
pub struct Sample {
    t: f64,
    v: f64,
}

impl Window {
    /// The window around the instant `now`, and its two ends as instants to the second.
    #[must_use]
    pub fn around(now: NaiveDateTime) -> (Window, NaiveDateTime, NaiveDateTime) {
        let now = seconds(now);
        let (from, to) = (now - 15.0 * DAY, now + 15.0 * DAY);
        (Window { from, now, to }, instant(from), instant(to))
    }
}

/// Epoch seconds of an instant.
#[expect(
    clippy::cast_precision_loss,
    reason = "epoch milliseconds of any instant a chain holds are exact in an f64"
)]
fn seconds(t: NaiveDateTime) -> f64 {
    t.and_utc().timestamp_millis() as f64 / 1000.0
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a window's ends are within days of an instant a chain holds"
)]
fn instant(seconds: f64) -> NaiveDateTime {
    DateTime::from_timestamp(seconds.floor() as i64, 0)
        .map_or(NaiveDateTime::MIN, |t| t.naive_utc())
}

/// The run through `window`'s now of `knots`, ascending in time, `None` for `∅`.
#[must_use]
pub fn through(
    window: Window,
    knots: impl IntoIterator<Item = (NaiveDateTime, Option<f64>)>,
) -> Thirty {
    let mut run = Vec::new();
    for (t, v) in knots {
        let t = seconds(t);
        match v {
            Some(v) => run.push(Sample { t, v }),
            None if t < window.now => run.clear(),
            None => break,
        }
    }
    let ahead = run.iter().position(|s| s.t >= window.now);
    match ahead {
        None => Thirty::Nothing,
        Some(k) => {
            let after = run.split_off(k + 1);
            let now = run[k];
            run.truncate(k);
            let label = label(window, now, &after);
            Thirty::Drawn {
                drawn: Drawn {
                    window,
                    past: run,
                    now,
                    after,
                    label,
                },
            }
        }
    }
}

const WATCH: f64 = 0.5;
const FINE: f64 = 0.7;

/// When the line from `now` through `after` first meets `x` going the way `crossed` says, met
/// between the sample before and the first that crossed.
fn crossing(now: Sample, after: &[Sample], x: f64, crossed: impl Fn(f64) -> bool) -> Option<f64> {
    let line: Vec<Sample> = std::iter::once(now).chain(after.iter().copied()).collect();
    let k = line.iter().position(|p| crossed(p.v))?;
    Some(match k.checked_sub(1).map(|j| line[j]) {
        None => line[k].t,
        Some(a) => {
            let b = line[k];
            a.t + (x - a.v) / (b.v - a.v) * (b.t - a.t)
        }
    })
}

fn plural(n: f64, unit: &str) -> String {
    format!(
        "{n} {unit}{}",
        if (n - 1.0).abs() < f64::EPSILON {
            ""
        } else {
            "s"
        }
    )
}

/// Hours up to three days, days past them.
fn span_words(dt: f64) -> String {
    if dt <= 3.0 * DAY {
        plural((dt / HOUR).round(), "hour")
    } else {
        plural((dt / DAY).round(), "day")
    }
}

fn within(dt: f64) -> String {
    if dt < HOUR / 2.0 {
        "within the hour".to_owned()
    } else {
        format!("in about {}", span_words(dt))
    }
}

/// `Fulfillment 62% now, watch; problem in about 30 hours`: the value, its band now, and the next
/// threshold it would cross for the worse, or from a problem the next it would cross for the
/// better.
fn label(window: Window, now: Sample, after: &[Sample]) -> String {
    let band = Band::of(Some(now.v));
    let said = format!(
        "Fulfillment {}% now, {}",
        (now.v * 100.0).round(),
        band.label().to_lowercase()
    );
    let rest = format!("for the next {}", span_words(window.to - window.now));
    let next = match band {
        Band::Fine => crossing(now, after, FINE, |v| v < FINE).map(|t| ("watch", t)),
        Band::Watch => crossing(now, after, WATCH, |v| v < WATCH).map(|t| ("problem", t)),
        Band::Problem | Band::Unpriced => {
            crossing(now, after, WATCH, |v| v >= WATCH).map(|t| ("watch", t))
        }
    };
    match next {
        Some((to, t)) => format!("{said}; {to} {}", within(t - now.t)),
        None => format!("{said} {rest}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use proptest::prelude::*;

    const NOW: f64 = 1_790_000_000.0;

    fn knots() -> impl Strategy<Value = Vec<(f64, Option<f64>)>> {
        let value = prop_oneof![
            1 => Just(None),
            1 => prop_oneof![Just(0.5), Just(0.7), Just(0.0), Just(1.0)].prop_map(Some),
            6 => (0..=1000u32).prop_map(|n| Some(f64::from(n) / 1000.0)),
        ];
        prop::collection::vec((0..=(30 * 24u32), value), 0..40).prop_map(|mut ks| {
            ks.sort_by_key(|(h, _)| *h);
            ks.into_iter()
                .map(|(h, v)| (NOW - 15.0 * DAY + f64::from(h) * HOUR, v))
                .collect()
        })
    }

    fn samples() -> impl Strategy<Value = (Sample, Vec<Sample>)> {
        let value = prop_oneof![
            Just(0.5),
            Just(0.7),
            (0..=1000u32).prop_map(|n| f64::from(n) / 1000.0)
        ];
        (
            value.clone(),
            prop::collection::vec((0..48u32, value), 0..20),
        )
            .prop_map(|(v, mut after)| {
                after.sort_by_key(|(h, _)| *h);
                let at = |h: u32| NOW + f64::from(h) * HOUR;
                (
                    Sample { t: NOW, v },
                    after
                        .into_iter()
                        .map(|(h, v)| Sample { t: at(h + 1), v })
                        .collect(),
                )
            })
    }

    proptest! {
        /// The first crossing below a threshold lies between the first sample that is worse and
        /// the one before it, and every sample before it is at or above the threshold.
        #[test]
        fn the_first_crossing_is_met_from_the_sample_before((now, after) in samples()) {
            let line: Vec<Sample> = std::iter::once(now).chain(after.iter().copied()).collect();
            for x in [WATCH, FINE] {
                let k = line.iter().position(|p| p.v < x);
                match (crossing(now, &after, x, |v| v < x), k) {
                    (None, None) => {}
                    (Some(t), Some(0)) => prop_assert_eq!(t.to_bits(), now.t.to_bits()),
                    (Some(t), Some(k)) => {
                        prop_assert!(line[k - 1].t <= t && t <= line[k].t);
                        prop_assert!(line[..k].iter().all(|p| p.v >= x));
                    }
                    (got, want) => prop_assert!(false, "{got:?} for {want:?}"),
                }
            }
        }

        /// The run holds no `∅`, keeps the knots' order, splits at now, and is every numbered
        /// knot after the last `∅` before now and before the first `∅` from now on.
        #[test]
        fn the_run_is_the_numbered_knots_through_now(ks in knots()) {
            let w = Window { from: NOW - 15.0 * DAY, now: NOW, to: NOW + 15.0 * DAY };
            let start = ks.iter().rposition(|(t, v)| v.is_none() && *t < w.now).map_or(0, |k| k + 1);
            let end = ks.iter().position(|(t, v)| v.is_none() && *t >= w.now).unwrap_or(ks.len());
            let run: Vec<Sample> = ks[start..end.max(start)]
                .iter()
                .filter_map(|(t, v)| v.map(|v| Sample { t: *t, v }))
                .collect();
            match through(w, ks.iter().map(|(t, v)| (instant(*t), *v))) {
                Thirty::Unheld => prop_assert!(false, "knots are of a held todo"),
                Thirty::Nothing => prop_assert!(run.iter().all(|s| s.t < w.now)),
                Thirty::Drawn { drawn } => {
                    prop_assert!(drawn.past.iter().all(|s| s.t < w.now));
                    prop_assert!(drawn.now.t >= w.now);
                    let again: Vec<Sample> = drawn.past.iter().copied().chain([drawn.now]).chain(drawn.after).collect();
                    prop_assert_eq!(again, run);
                }
            }
        }
    }
}
