//! The figures of a priority or a deadline, read back from the term that states them.

use prodrome_data::instant::Instant;
use prodrome_term::fpl::Delta;
use prodrome_term::term::{KernelF, Term, TermF};

/// What a term says as a priority or a deadline. A term states it in the old form, the leaf
/// itself, or in the plan value's form C, the leaf of the todo's own state under an offset
/// (`prodrome_fpl::plan::translate`); both read the same.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stated {
    /// A priority: a fulfillment that does not move.
    Flat {
        /// The fulfillment, as a ratio.
        value: f64,
    },
    /// A deadline: a decay toward a date.
    Decay {
        /// The fulfillment at the start of the lead-up.
        start: f64,
        /// The fulfillment at the deadline.
        end: f64,
        /// When the deadline is reached.
        end_date: Instant,
        /// How long the decay runs.
        lead_up: Delta,
        /// The earliest the decay may begin.
        start_date: Option<Instant>,
    },
}

impl Stated {
    /// What `kernel` states, or `None` for any other term: a cycle, a drawn curve, a call, a
    /// group of other todos. `below` opens a child to its kernel, `None` for a node that is not
    /// one, so a term and an explanation of one are read by the same function.
    pub fn of<T>(kernel: &KernelF<T>, below: impl Fn(&T) -> Option<&KernelF<T>>) -> Option<Stated> {
        match kernel {
            KernelF::Flat { value } => Some(Stated::Flat { value: *value }),
            KernelF::Decay {
                start,
                end,
                end_date,
                lead_up,
                start_date,
            } => Some(Stated::Decay {
                start: *start,
                end: *end,
                end_date: *end_date,
                lead_up: *lead_up,
                start_date: *start_date,
            }),
            KernelF::Offset { delta, term } => match below(term)? {
                KernelF::Flat { value } if value.total_cmp(&0.0).is_eq() => {
                    Some(Stated::Flat { value: *delta })
                }
                KernelF::Decay {
                    start,
                    end,
                    end_date,
                    lead_up,
                    start_date,
                } if end.total_cmp(&0.0).is_eq() => Some(Stated::Decay {
                    start: delta + start * (1.0 - delta),
                    end: *delta,
                    end_date: *end_date,
                    lead_up: *lead_up,
                    start_date: *start_date,
                }),
                _ => None,
            },
            _ => None,
        }
    }
}

impl Stated {
    /// What `term` states, or `None` for any other term.
    #[must_use]
    pub fn of_term(term: &Term) -> Option<Stated> {
        fn kernel(term: &Term) -> Option<&KernelF<Term>> {
            match term.out() {
                TermF::Kernel(kernel) => Some(kernel),
                TermF::Ref { .. } | TermF::Call { .. } => None,
            }
        }
        Stated::of(kernel(term)?, kernel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::todo::{Deadline, Price};
    use chrono::{Duration, NaiveDate};
    use prodrome_term::fpl;
    use suzatary_base::capability::Datetime;
    use suzatary_base::zone::{Moment, Zone};

    fn rounded(stated: Stated) -> Stated {
        let to_nine = |ratio: f64| (ratio * 1e9).round() / 1e9;
        match stated {
            Stated::Flat { value } => Stated::Flat {
                value: to_nine(value),
            },
            Stated::Decay {
                start,
                end,
                end_date,
                lead_up,
                start_date,
            } => Stated::Decay {
                start: to_nine(start),
                end: to_nine(end),
                end_date,
                lead_up,
                start_date,
            },
        }
    }

    /// Stored todos hold the old form until the migration runs, and every new write holds form C:
    /// both must read as the price that was written, or a translated todo would read as a custom
    /// term.
    #[test]
    fn a_priority_and_a_deadline_read_back_as_written_in_both_forms() {
        let zone = Zone::UTC;
        let now = Moment {
            at: Datetime::new(2026, 9, 5, 12, 30, 0, 0).expect("a real instant"),
            zone,
        };
        let day = |d| NaiveDate::from_ymd_opt(2026, 10, d).expect("a real day");
        let due = Deadline {
            end_date: day(20),
            start_percent: 70,
            end_percent: 10,
            lead_up: Some(Duration::weeks(3)),
            start_date: Some(day(1)),
        };
        let cases = [
            (
                Price::Flat { percent: 40 },
                fpl::mk_flat(0.4).expect("a flat"),
                Stated::Flat { value: 0.4 },
            ),
            (
                Price::Deadline(due.clone()),
                due.term(zone).expect("a decay"),
                Stated::Decay {
                    start: 0.7,
                    end: 0.1,
                    end_date: zone.end(day(20)),
                    lead_up: Duration::weeks(3),
                    start_date: Some(zone.start(day(1))),
                },
            ),
        ];
        for (price, old, stated) in cases {
            let written = price.term("todo", now, None).expect("a term");
            assert_ne!(written, old, "{price:?} is written in form C");
            for term in [&written, &old] {
                assert_eq!(
                    Stated::of_term(term).map(rounded),
                    Some(stated),
                    "{price:?} reads back"
                );
            }
        }
    }
}
