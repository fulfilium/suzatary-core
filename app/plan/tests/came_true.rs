//! The reading of moves is a function of the store's events alone, and a move whose situation was
//! never written after its action closed is unknown, whatever else the store holds.

use std::num::NonZeroU32;

use chrono::{Duration, NaiveDate};
use prodrome_data::event::TodoId;
use prodrome_data::instant::Instant;
use prodrome_data::level::{Level, Likelihood};
use prodrome_data::moves::{Bound, Move};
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

/// A move of a situation, as a gain or as a cost, to a percent, with a likelihood in tenths.
#[derive(Debug, Clone)]
struct Made {
    situation: usize,
    gain: bool,
    percent: u8,
    tenths: u8,
}

impl Made {
    fn of(&self) -> (TodoId, Move) {
        let level = Level::new(f64::from(self.percent) / 100.0).expect("a level");
        let bound = if self.gain {
            Bound::AtLeast { level }
        } else {
            Bound::AtMost { level }
        };
        let likelihood = Likelihood::new(f64::from(self.tenths) / 10.0).expect("a likelihood");
        (
            id(&format!("s{}", self.situation)),
            Move { bound, likelihood },
        )
    }
}

fn made() -> impl Strategy<Value = Made> {
    (0..3usize, any::<bool>(), 0..=100u8, 1..=10u8).prop_map(
        |(situation, gain, percent, tenths)| Made {
            situation,
            gain,
            percent,
            tenths,
        },
    )
}

/// An action closed at `second`, a level written at `second`: the events of a store.
#[derive(Debug, Clone)]
enum Event {
    Closed {
        todo: usize,
        second: i64,
        moves: Vec<Made>,
    },
    Level {
        situation: usize,
        second: i64,
        percent: u8,
    },
}

fn events() -> impl Strategy<Value = Vec<Event>> {
    let closed = (
        0..20usize,
        0..(70 * DAY),
        prop::collection::vec(made(), 1..3),
    )
        .prop_map(|(todo, second, moves)| Event::Closed {
            todo,
            second,
            moves,
        });
    let level =
        (0..3usize, -(5 * DAY)..(80 * DAY), 0..=100u8).prop_map(|(situation, second, percent)| {
            Event::Level {
                situation,
                second,
                percent,
            }
        });
    prop::collection::vec(prop_oneof![closed, level], 0..40)
}

fn ledger(events: &[Event]) -> Ledger {
    let mut ledger = Ledger::default();
    for event in events {
        match event {
            Event::Closed {
                todo,
                second,
                moves,
            } => {
                ledger.closed.insert(
                    (at(*second), id(&format!("a{todo}"))),
                    moves.iter().map(Made::of).collect(),
                );
            }
            Event::Level {
                situation,
                second,
                percent,
            } => {
                ledger
                    .levels
                    .entry(id(&format!("s{situation}")))
                    .or_default()
                    .insert(at(*second), f64::from(*percent) / 100.0);
            }
        }
    }
    ledger
}

fn bits(value: Option<f64>) -> Option<u64> {
    value.map(f64::to_bits)
}

proptest! {
    /// Actions whose situations were not written between their close and a week after it count
    /// as unknown, and move no share and no mean.
    #[test]
    fn a_move_never_written_after_its_close_is_unknown_and_moves_no_reading(
        base in events(),
        closes in prop::collection::vec((0..(50 * DAY), 0..2usize, 1..=10u8, any::<bool>(), 0..=100u8), 0..8),
    ) {
        let before = CameTrue::of(&ledger(&base), window());
        let mut extended = ledger(&base);
        for (n, (second, writes, tenths, gain, percent)) in closes.iter().enumerate() {
            let situation = id(&format!("quiet{n}"));
            let made = Made { situation: 0, gain: *gain, percent: *percent, tenths: *tenths };
            let (_, one) = made.of();
            extended.closed.insert((at(*second), id(&format!("x{n}"))), vec![(situation.clone(), one)]);
            // Written at the close and after its week, never in between.
            let writes = (0..*writes).map(|k| {
                let k = i64::try_from(k).expect("small");
                (if k == 0 { at(*second) } else { at(*second + (AFTER + k) * DAY + 1) }, 0.5)
            });
            extended.levels.entry(situation).or_default().extend(writes);
        }
        let after = CameTrue::of(&extended, window());
        for (situation, moved) in &before.situations {
            prop_assert_eq!(after.situations.get(situation), Some(moved));
        }
        let (old, new) = (before.overall(), after.overall());
        for (old, new) in [(old.gains, new.gains), (old.costs, new.costs)] {
            prop_assert_eq!((old.known, old.came_true), (new.known, new.came_true));
            prop_assert_eq!(bits(old.share()), bits(new.share()));
            prop_assert_eq!(bits(old.mean_gap()), bits(new.mean_gap()));
            prop_assert_eq!(bits(old.weighted_gap()), bits(new.weighted_gap()));
        }
        let added: usize = after.situations.values().map(|moved| moved.pooled().unknown).sum::<usize>()
            - before.situations.values().map(|moved| moved.pooled().unknown).sum::<usize>();
        prop_assert_eq!(added, closes.iter().filter(|(second, ..)| *second > 0).count());
    }

    /// The same events in any order give the same reading, and events after the window's end
    /// give none of their own.
    #[test]
    fn the_reading_is_a_function_of_the_events_up_to_the_window_end(
        base in events(),
        later in prop::collection::vec((60 * DAY + 1..90 * DAY, 0..3usize, 0..=100u8), 0..6),
    ) {
        let forward = CameTrue::of(&ledger(&base), window());
        let mut reversed = base.clone();
        reversed.reverse();
        prop_assert_eq!(&CameTrue::of(&ledger(&reversed), window()), &forward);
        let mut extended = base;
        for (second, situation, percent) in &later {
            extended.push(Event::Level { situation: *situation, second: *second, percent: *percent });
            extended.push(Event::Closed {
                todo: 19,
                second: *second,
                moves: vec![Made { situation: *situation, gain: true, percent: *percent, tenths: 10 }],
            });
        }
        prop_assert_eq!(CameTrue::of(&ledger(&extended), window()), forward);
    }
}
