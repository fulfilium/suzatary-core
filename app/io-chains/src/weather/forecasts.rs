//! The answers a weather store holds, and the line the briefing prints from them.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use prodrome_declared::{Declaration, Declared};

use suzatary_services::weather::line;

use super::Answer;
use super::answer::{REGISTERS, key};

/// Each key's candidate answers, least object name first: one is the answer, more a conflict.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Forecasts {
    answers: BTreeMap<String, Vec<Answer>>,
    /// Writes that did not read as an answer.
    unread: usize,
}

impl Forecasts {
    /// Whether a store at `schema` has every register this reads.
    #[must_use]
    pub fn reads(schema: &Declaration) -> bool {
        REGISTERS.iter().all(|name| schema.register(name).is_some())
    }

    /// The answers `events` say, which the stores' registers still hold.
    #[must_use]
    pub fn of(events: &[Declared]) -> Self {
        let mut read = Self::default();
        for event in events {
            match Answer::of(event) {
                Ok((key, answer)) => {
                    let candidates = read.answers.entry(key).or_default();
                    if !candidates.contains(&answer) {
                        candidates.push(answer);
                    }
                }
                Err(_) => read.unread += 1,
            }
        }
        read
    }

    /// The briefing's line for `place` on `day` from `now_hour`: the first of several answers
    /// and a note, or a line saying there is none.
    #[must_use]
    pub fn line(&self, place: &str, day: NaiveDate, now_hour: u32) -> String {
        let Some([answer, rest @ ..]) = self.answers.get(&key(place, day)).map(Vec::as_slice)
        else {
            return match self.unread {
                0 => format!("no forecast: the store holds no answer for {day}."),
                unread => format!(
                    "no forecast: the store holds no answer for {day} ({unread} it cannot read)."
                ),
            };
        };
        let said = line(&answer.hours, now_hour, answer.low_c, answer.high_c);
        match rest.len() {
            0 => said,
            others => format!("{said}  [{others} other answer(s) disagree; this is the first]"),
        }
    }
}
