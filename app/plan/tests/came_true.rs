//! The reading of links is a function of the ledger alone, and a link whose goal was never judged
//! after its action closed is unknown, whatever else the ledger holds.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use chrono::{Duration, NaiveDate};
use prodrome_data::event::TodoId;
use prodrome_data::instant::Instant;
use proptest::prelude::*;
use suzatary_plan::came_true::{CameTrue, Window};
use suzatary_plan::ledger::Ledger;

const AFTER: i64 = 7;
const DAY: i64 = 86_400;

fn start() -> Instant {
    NaiveDate::from_ymd_opt(2026, 1, 1)
        .and_then(|day| day.and_hms_opt(0, 0, 0))
        .expect("a real instant")
}

fn at(seconds: i64) -> Instant {
    start() + Duration::seconds(seconds)
}

fn window() -> Window {
    Window {
        from: at(0),
        until: at(60 * DAY),
        after: NonZeroU32::new(7).expect("above none"),
    }
}

fn id(name: &str) -> TodoId {
    TodoId::new(name).expect("an id")
}

fn goal() -> impl Strategy<Value = (usize, u8)> {
    (0..3usize, 0..=100u8)
}

fn level(percent: u8) -> f64 {
    f64::from(percent) / 100.0
}

/// An action closed at `second` with the level it claims of each goal, or a goal judged at
/// `second`.
#[derive(Debug, Clone)]
enum Event {
    Closed {
        todo: usize,
        second: i64,
        claims: Vec<(usize, u8)>,
    },
    Judged {
        goal: usize,
        second: i64,
        percent: u8,
    },
}

fn events() -> impl Strategy<Value = Vec<Event>> {
    let closed = (
        0..20usize,
        0..(70 * DAY),
        prop::collection::vec(goal(), 1..3),
    )
        .prop_map(|(todo, second, claims)| Event::Closed {
            todo,
            second,
            claims,
        });
    let judged =
        (0..3usize, -(5 * DAY)..(80 * DAY), 0..=100u8).prop_map(|(goal, second, percent)| {
            Event::Judged {
                goal,
                second,
                percent,
            }
        });
    prop::collection::vec(prop_oneof![closed, judged], 0..40)
}

fn ledger(events: &[Event]) -> Ledger {
    let mut ledger = Ledger::default();
    for event in events {
        match event {
            Event::Closed {
                todo,
                second,
                claims,
            } => {
                ledger.closed.insert(
                    (at(*second), id(&format!("a{todo}"))),
                    claims
                        .iter()
                        .map(|(goal, percent)| (id(&format!("s{goal}")), level(*percent)))
                        .collect(),
                );
            }
            Event::Judged {
                goal,
                second,
                percent,
            } => {
                ledger
                    .levels
                    .entry(id(&format!("s{goal}")))
                    .or_default()
                    .insert(at(*second), level(*percent));
            }
        }
    }
    ledger
}

fn bits(value: Option<f64>) -> Option<u64> {
    value.map(f64::to_bits)
}

proptest! {
    /// Actions whose goals were not judged between their close and a week after it count as
    /// unknown, and move no share and no mean.
    #[test]
    fn a_link_with_no_judgment_after_its_close_is_unknown_and_moves_no_reading(
        base in events(),
        closes in prop::collection::vec((0..(50 * DAY), 0..2usize, 0..=100u8), 0..8),
    ) {
        let before = CameTrue::of(&ledger(&base), window());
        let mut extended = ledger(&base);
        for (n, (second, writes, percent)) in closes.iter().enumerate() {
            let goal = id(&format!("quiet{n}"));
            extended.closed.insert(
                (at(*second), id(&format!("x{n}"))),
                BTreeMap::from([(goal.clone(), level(*percent))]),
            );
            // Judged at the close and after its week, never in between.
            let judged = [at(*second), at(*second + (AFTER + 1) * DAY)];
            extended.levels.entry(goal).or_default().extend(judged.into_iter().take(*writes + 1).map(|at| (at, 0.5)));
        }
        let after = CameTrue::of(&extended, window());
        for (goal, tally) in &before.situations {
            prop_assert_eq!(after.situations.get(goal), Some(tally));
        }
        let (old, new) = (before.overall(), after.overall());
        prop_assert_eq!((old.known, old.came_true), (new.known, new.came_true));
        prop_assert_eq!(bits(old.share()), bits(new.share()));
        prop_assert_eq!(bits(old.mean_gap()), bits(new.mean_gap()));
        prop_assert_eq!(
            new.unknown - old.unknown,
            closes.iter().filter(|(second, ..)| *second > 0).count()
        );
    }

    /// Closes and judgments after the window's end change nothing.
    #[test]
    fn the_reading_is_a_function_of_the_events_up_to_the_window_end(
        base in events(),
        later in prop::collection::vec((60 * DAY + 1..90 * DAY, goal()), 0..6),
    ) {
        let read = CameTrue::of(&ledger(&base), window());
        let mut extended = base;
        for (second, (goal, percent)) in later {
            extended.push(Event::Judged { goal, second, percent });
            extended.push(Event::Closed { todo: 19, second, claims: vec![(goal, percent)] });
        }
        prop_assert_eq!(CameTrue::of(&ledger(&extended), window()), read);
    }
}
