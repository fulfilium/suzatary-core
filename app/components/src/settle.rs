use std::num::NonZeroU32;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use viewtree::machine::Machine;

use crate::share::Share;

/// A share that moves to a new one over a time, as a machine on the host's frame clock. Its reading,
/// `shown`, is a closed form of the instant and of the last `set`, so a frame that comes late or never
/// leaves the same picture; the frames only tell the machine that it has arrived.
///
/// An instant is milliseconds on the host's frame clock.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "Settle")]
pub enum Settle {
    Resting {
        share: Share,
    },
    Moving {
        from: Share,
        to: Share,
        #[ts(type = "number")]
        since: u64,
        over: NonZeroU32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "SettleEvent")]
pub enum Event {
    /// Start at rest, as a pie does that is drawn for the first time.
    Rest { to: Share },
    /// A new share, told at `at`, to be reached in `over` milliseconds; none at all with reduced motion.
    Set {
        to: Share,
        #[ts(type = "number")]
        at: u64,
        over: u32,
    },
    /// One tick of the frame clock.
    Frame {
        #[ts(type = "number")]
        at: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "SettleQuestion")]
pub enum Question {
    Shown {
        #[ts(type = "number")]
        at: u64,
    },
}

impl Default for Settle {
    fn default() -> Self {
        Settle::Resting {
            share: Share::EMPTY,
        }
    }
}

/// The path from 0 to 1 that starts and ends slowly, over `t` in [0, 1].
fn eased(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

impl Settle {
    #[must_use]
    pub fn resting(share: Share) -> Settle {
        Settle::Resting { share }
    }

    /// The share the draw shows at `at`. It reads no state of its own, so asking again changes nothing.
    #[must_use]
    pub fn shown(&self, at: u64) -> Share {
        match *self {
            Settle::Resting { share } => share,
            Settle::Moving {
                from,
                to,
                since,
                over,
            } => {
                let spent = at.saturating_sub(since);
                if spent >= u64::from(over.get()) {
                    return to;
                }
                let t = Duration::from_millis(spent)
                    .div_duration_f64(Duration::from_millis(u64::from(over.get())));
                Share::clamped(from.get() + (to.get() - from.get()) * eased(t))
            }
        }
    }

    /// Whether the host must keep asking for frames.
    #[must_use]
    pub fn moving(&self) -> bool {
        matches!(self, Settle::Moving { .. })
    }

    /// A new share, told at `at`. A share that is moving starts from where it is now, never from where
    /// it began.
    pub fn set(&mut self, to: Share, at: u64, over: u32) {
        let from = self.shown(at);
        *self = match NonZeroU32::new(over) {
            Some(over) if from != to => Settle::Moving {
                from,
                to,
                since: at,
                over,
            },
            _ => Settle::Resting { share: to },
        };
    }

    /// One tick of the frame clock, from the host's loop alone: a share that has arrived rests.
    pub fn frame(&mut self, at: u64) {
        if let Settle::Moving {
            to, since, over, ..
        } = *self
            && at.saturating_sub(since) >= u64::from(over.get())
        {
            *self = Settle::Resting { share: to };
        }
    }
}

impl Machine for Settle {
    type Event = Event;
    type Question = Question;
    type Answer = Share;

    fn step(&self, event: Event) -> Option<Settle> {
        let mut next = *self;
        match event {
            Event::Rest { to } => next = Settle::resting(to),
            Event::Set { to, at, over } => next.set(to, at, over),
            Event::Frame { at } => next.frame(at),
        }
        (next != *self).then_some(next)
    }

    fn ask(&self, question: &Question) -> Share {
        match *question {
            Question::Shown { at } => self.shown(at),
        }
    }
}
