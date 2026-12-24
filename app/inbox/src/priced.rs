//! A todo's cycle as a call spells it: one of two shapes, over three arguments.

use schemars::JsonSchema;
use serde::Deserialize;

use crate::verb::Caught;
use suzatary_base::refusal::{Refusal, shown};
use suzatary_record::todo::{Cycle, Price};

/// The cycle arguments of a call, each read only once the others make it matter, so a fault in
/// one the call does not use is never raised.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(default)]
pub struct Priced {
    pub(crate) recur_every_days: Caught<Option<usize>>,
    pub(crate) periodic_every_days: Caught<Option<usize>>,
    pub(crate) cycle_from_priority: Caught<Option<String>>,
    pub(crate) cycle_to_priority: Caught<Option<String>>,
}

/// What a call that spells two cycles is told.
pub(crate) const PRICE_SPELLINGS: &str = "a cycle is ONE of `recur_every_days` or \
     `periodic_every_days`: they are different cycles and a todo holds one";

impl Priced {
    /// The one cycle the call names, if any; two are refused, since a todo holds one.
    pub fn price(&self) -> Result<Option<Price>, Refusal> {
        let recur = self
            .cycle(&self.recur_every_days, "recur_every_days")?
            .map(Price::Recur);
        let periodic = self
            .cycle(&self.periodic_every_days, "periodic_every_days")?
            .map(Price::Periodic);
        if recur.is_none()
            && periodic.is_none()
            && (self.cycle_from_priority.read()?.is_some()
                || self.cycle_to_priority.read()?.is_some())
        {
            return Err(Refusal::bad_request(
                "`cycle_from_priority` and `cycle_to_priority` shape a cycle: give \
                 `recur_every_days` or `periodic_every_days` with them",
            ));
        }
        match (recur, periodic) {
            (Some(_), Some(_)) => Err(Refusal::bad_request(PRICE_SPELLINGS)),
            (one, other) => Ok(one.or(other)),
        }
    }

    /// A cycle when `days` is given, which then needs both ends.
    fn cycle(&self, days: &Caught<Option<usize>>, name: &str) -> Result<Option<Cycle>, Refusal> {
        let Some(days) = *days.read()? else {
            return Ok(None);
        };
        let end = |part: &Caught<Option<String>>, field: &str| match part.read()? {
            Some(text) => percent(text, field),
            None => Err(Refusal::bad_request(format!(
                "`{name}` needs both ends of its cycle: `cycle_from_priority` and \
                 `cycle_to_priority`"
            ))),
        };
        Ok(Some(Cycle {
            days: u32::try_from(days).map_err(|_| wrong(name, "a number of days"))?,
            from_percent: end(&self.cycle_from_priority, "cycle_from_priority")?,
            to_percent: end(&self.cycle_to_priority, "cycle_to_priority")?,
        }))
    }
}

fn wrong(name: &str, wanted: &str) -> Refusal {
    Refusal::bad_request(format!("{name} must be {wanted}"))
}

/// `YYYY-MM-DD`, refused naming `field`.
pub fn day_of(text: &str, field: &str) -> Result<chrono::NaiveDate, Refusal> {
    suzatary_base::day::parse_day(text)
        .map_err(|failed| Refusal::bad_request(format!("{field} {failed}")))
}

/// `'65%'` as a whole number of percent.
pub(crate) fn percent(text: &str, field: &str) -> Result<u32, Refusal> {
    let refuse = || {
        Refusal::bad_request(format!(
            "{field} must be a whole-number percentage like '65%', got {}. \
             It is a FULFILLMENT, so LOW means urgent.",
            shown(text)
        ))
    };
    let digits = text.strip_suffix('%').ok_or_else(refuse)?;
    // `065%` is a typo, not a guess to make about a fulfillment.
    if !(digits == "100"
        || (matches!(digits.len(), 1 | 2) && digits.bytes().all(|b| b.is_ascii_digit())))
    {
        return Err(refuse());
    }
    digits.parse().map_err(|_| refuse())
}
