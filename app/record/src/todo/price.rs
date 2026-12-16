//! What a todo is worth, as every writer authors it and a proposed act stores it.

use prodrome_data::literal::codec::{Constructor, Fields, Literal, arm, no_arm, record};
use prodrome_data::literal::{ProdromeError, Value};
use prodrome_term::fpl;
use prodrome_term::term::{KernelF, Term, TermF};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::todo::Cycle;
use suzatary_base::refusal::Refusal;
use suzatary_base::zone::Moment;

/// A todo's cycle, since a todo carrying two has no defined value. Percentages are whole; low is
/// urgent. The serde form is a verb's argument.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "how", rename_all = "lowercase")]
pub enum Price {
    /// A chore whose cycle restarts at every pass (`Tended`); before the first pass it is the
    /// price it replaces, or for a new todo the cycle from its creation.
    Recur(Cycle),
    /// The cycle repeated on the calendar from the instant it is authored, whatever is done.
    Periodic(Cycle),
}

impl Price {
    /// The term this price is, for `todo`, authored at `now` over `replaced`, the todo's own term
    /// before it (`None` for a new todo).
    ///
    /// A `Recur` over a todo already recurring waits on that one's pending price rather than
    /// nesting it: with no pass yet the two read the same, and after one neither reads it.
    ///
    /// # Errors
    /// A percentage over 100, a cycle or lead-up out of range, or a term the evaluator refuses.
    pub fn term(&self, todo: &str, now: Moment, replaced: Option<&Term>) -> Result<Term, Refusal> {
        let anchor = fpl::instant_of(now.at);
        match self {
            Price::Recur(cycle) => {
                let body = cycle.ramp(anchor)?;
                let pending = match replaced {
                    None => body.clone(),
                    Some(term) => match term.out() {
                        TermF::Kernel(KernelF::Recur {
                            todo: over,
                            pending,
                            ..
                        }) if over == todo => pending.clone(),
                        _ => term.clone(),
                    },
                };
                fpl::mk_recur(todo.to_owned(), anchor, body, pending).map_err(refused)
            }
            Price::Periodic(cycle) => {
                fpl::mk_periodic(cycle.span(), anchor, cycle.ramp(anchor)?).map_err(refused)
            }
        }
    }
}

/// `FlatPrice(percent)`: how a reprice card stores a situation's level, and how an older add or
/// update stored a flat price, which the inbox keeps as a retired act.
pub const FLAT_PRICE: Constructor = ("FlatPrice", &["percent"]);
/// `DeadlinePrice(end_date, start_percent, end_percent, lead_up_days, start_date)`: how an older card
/// stored a deadline, which the inbox keeps as a retired act.
pub const DEADLINE_PRICE: Constructor = (
    "DeadlinePrice",
    &[
        "end_date",
        "start_percent",
        "end_percent",
        "lead_up_days",
        "start_date",
    ],
);
/// `RecurPrice(days, from_percent, to_percent)`.
pub const RECUR_PRICE: Constructor = ("RecurPrice", &["days", "from_percent", "to_percent"]);
/// `PeriodicPrice(days, from_percent, to_percent)`.
pub const PERIODIC_PRICE: Constructor = ("PeriodicPrice", &["days", "from_percent", "to_percent"]);

fn cycle(signature: Constructor, cycle: &Cycle) -> Value {
    record(
        signature,
        vec![
            cycle.days.to_value(),
            cycle.from_percent.to_value(),
            cycle.to_percent.to_value(),
        ],
    )
}

fn cycle_of(value: &Value, signature: Constructor) -> Result<Cycle, ProdromeError> {
    let fields = Fields::of(value, signature)?;
    Ok(Cycle {
        days: fields.get("days")?,
        from_percent: fields.get("from_percent")?,
        to_percent: fields.get("to_percent")?,
    })
}

fn refused(failed: impl std::fmt::Display) -> Refusal {
    Refusal::bad_request(failed.to_string())
}

/// A whole percentage as the ratio the evaluator takes.
///
/// # Errors
/// Over 100, naming `field`.
pub fn ratio(percent: u32, field: &str) -> Result<f64, Refusal> {
    if percent > 100 {
        return Err(Refusal::bad_request(format!(
            "{field} must be a whole-number percentage like '65%', got {percent}%. \
             It is a FULFILLMENT, so LOW means urgent."
        )));
    }
    Ok(f64::from(percent) / 100.0)
}

// By hand: its reads refuse as `Fields` does.
impl Literal for Price {
    fn to_value(&self) -> Value {
        match self {
            Price::Recur(recur) => cycle(RECUR_PRICE, recur),
            Price::Periodic(periodic) => cycle(PERIODIC_PRICE, periodic),
        }
    }

    fn from_value(value: &Value) -> Result<Self, ProdromeError> {
        Ok(match arm(value)? {
            "RecurPrice" => Price::Recur(cycle_of(value, RECUR_PRICE)?),
            "PeriodicPrice" => Price::Periodic(cycle_of(value, PERIODIC_PRICE)?),
            other => return Err(no_arm("Price", other)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shapes as the inbox stores them.
    #[test]
    fn a_price_prints_as_a_stored_act_spells_it() {
        let printed = |price: &Price| serde_json::to_string(price).expect("prints");
        assert_eq!(
            printed(&Price::Recur(Cycle {
                days: 60,
                from_percent: 100,
                to_percent: 30
            })),
            r#"{"how":"recur","days":60,"from_percent":100,"to_percent":30}"#
        );
    }
}
