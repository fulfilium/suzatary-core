//! The test world several suites write the same way: a clock stopped at one instant, an entropy
//! that never repeats a key or one that never changes, one owner, and instants counted in minutes.

use std::sync::atomic::{AtomicU64, Ordering};

use prodrome_data::event::Actor;
use prodrome_data::literal::Datetime;
use suzatary_base::capability::{Clock, Entropy};

#[cfg(feature = "deployment")]
pub mod deployment;
pub mod mail;
pub mod vault;

/// Each draw is the next number, so no two keys of one test are alike.
#[derive(Default)]
pub struct Counting(AtomicU64);

impl Entropy for Counting {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), String> {
        bytes.fill(0);
        bytes[..8].copy_from_slice(&self.0.fetch_add(1, Ordering::Relaxed).to_le_bytes());
        Ok(())
    }
}

/// A clock stopped at one instant.
pub struct At(pub Datetime);

impl Clock for At {
    fn now(&self) -> Datetime {
        self.0
    }
}

/// The owner every suite writes as.
#[must_use]
pub fn ada() -> Actor {
    Actor::new("ada").expect("an actor")
}

/// `n` minutes after 09:00 on the suites' day, rolling over into later hours.
#[must_use]
pub fn minutes(n: u32) -> Datetime {
    Datetime::new(2026, 10, 6, 9 + n / 60, n % 60, 0, 0).expect("an instant")
}

impl Counting {
    /// Draws that begin at `n`, for two keepers of one test that must not draw alike.
    #[must_use]
    pub fn starting_at(n: u64) -> Self {
        Self(AtomicU64::new(n))
    }
}

/// A seeded source of picks below a bound, so that a failing order replays.
pub fn rand_order(seed: u64) -> impl FnMut(usize) -> usize {
    let mut state = seed | 1;
    move |bound| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state % u64::try_from(bound).expect("a bound")).expect("below the bound")
    }
}

/// `items` in the order `pick` draws.
pub fn shuffle<T>(items: &mut [T], pick: &mut impl FnMut(usize) -> usize) {
    for at in (1..items.len()).rev() {
        items.swap(at, pick(at + 1));
    }
}

/// Every draw is the byte `self.0`, so a key or state of one test is known.
pub struct Fixed(pub u8);

impl Entropy for Fixed {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), String> {
        bytes.fill(self.0);
        Ok(())
    }
}
