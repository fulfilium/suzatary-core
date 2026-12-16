//! Draws that move each situation's level, and how much of a reading's order the draws keep.

use std::collections::BTreeSet;
use std::fmt;
use std::num::NonZeroU32;

use prodrome_data::event::TodoId;
use thiserror::Error;

use crate::tally::count;

/// How many rows count as the top of an order.
const TOP: usize = 10;

/// What the flags of a jitter ask for and the readings cannot take.
#[derive(Debug, Error, PartialEq, Eq)]
#[error("the spread is a number from 0 to 1, got {0}")]
pub struct SpreadRefused(String);

/// A number of draws, each moving every situation's level by a uniform amount in `[-spread,
/// +spread]` and clamping it to `[0, 1]`. The seed fixes the draws, so a run repeats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Jitter {
    spread: f64,
    draws: NonZeroU32,
    seed: u64,
}

impl Jitter {
    pub fn new(spread: f64, draws: NonZeroU32, seed: u64) -> Result<Jitter, SpreadRefused> {
        if (0.0..=1.0).contains(&spread) {
            Ok(Jitter {
                spread,
                draws,
                seed,
            })
        } else {
            Err(SpreadRefused(spread.to_string()))
        }
    }

    pub(super) fn draws(&self) -> impl Iterator<Item = Draw> {
        let Jitter {
            spread,
            draws,
            seed,
        } = *self;
        (0..draws.get()).map(move |n| Draw {
            spread,
            salt: mix(seed ^ mix(u64::from(n))),
        })
    }
}

impl fmt::Display for Jitter {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            "jitter: spread {}, {} draws, seed {}",
            self.spread, self.draws, self.seed
        )
    }
}

/// One draw: the move of each situation, which its name and the draw's salt fix.
#[derive(Debug, Clone, Copy)]
pub(super) struct Draw {
    spread: f64,
    salt: u64,
}

impl Draw {
    /// The draw that moves nothing: the levels as written, held flat.
    pub(super) fn still() -> Draw {
        Draw {
            spread: 0.0,
            salt: 0,
        }
    }

    /// `level` of the situation `goal` after the draw.
    pub(super) fn level(&self, goal: &TodoId, level: f64) -> f64 {
        let name = goal
            .as_str()
            .bytes()
            .fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
            });
        let [a, b, c, d, ..] = mix(self.salt ^ name).to_be_bytes();
        let unit = f64::from(u32::from_be_bytes([a, b, c, d])) / 4_294_967_296.0;
        (level + self.spread * (2.0 * unit - 1.0)).clamp(0.0, 1.0)
    }
}

/// The output step of the splitmix generator: a bijection that spreads a counter over all 64 bits.
fn mix(x: u64) -> u64 {
    let x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Each reading's order of the todos both price, the most urgent first.
pub(super) struct Orders {
    pub today: Vec<TodoId>,
    pub links: Vec<TodoId>,
}

impl Orders {
    /// The orders with only the todos of `ids`.
    pub(super) fn among(mut self, ids: &BTreeSet<TodoId>) -> Orders {
        self.today.retain(|id| ids.contains(id));
        self.links.retain(|id| ids.contains(id));
        self
    }
}

/// What one reading's order keeps of itself over the draws: how often its first row stays first,
/// and for each draw how many of its top ten stay in the top ten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    draws: usize,
    first: usize,
    kept: Vec<usize>,
}

impl Held {
    /// The order `base`, most urgent first, against the order of each draw.
    pub(super) fn of(base: &[TodoId], draws: impl Iterator<Item = Vec<TodoId>>) -> Held {
        let top = &base[..base.len().min(TOP)];
        let mut held = Held {
            draws: 0,
            first: 0,
            kept: Vec::new(),
        };
        for order in draws {
            held.draws += 1;
            held.first += usize::from(order.first() == base.first());
            let moved = &order[..order.len().min(TOP)];
            held.kept
                .push(top.iter().filter(|id| moved.contains(id)).count());
        }
        held
    }

    /// The draws in which the first row stayed first.
    #[must_use]
    pub fn first(&self) -> usize {
        self.first
    }

    /// For each draw, how many of the top ten stayed in it.
    #[must_use]
    pub fn kept(&self) -> &[usize] {
        &self.kept
    }
}

impl fmt::Display for Held {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sum: usize = self.kept.iter().sum();
        write!(
            out,
            "first row stays first in {} of {} draws; top ten kept: mean {:.2}, min {}, max {}",
            self.first,
            self.draws,
            count(sum) / count(self.draws),
            self.kept.iter().min().copied().unwrap_or(0),
            self.kept.iter().max().copied().unwrap_or(0),
        )
    }
}

/// Both readings under the same draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jittered {
    pub today: Held,
    pub links: Held,
}

impl fmt::Display for Jittered {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(out, "today: {}", self.today)?;
        write!(out, "links: {}", self.links)
    }
}
