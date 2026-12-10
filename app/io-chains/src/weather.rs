//! The weather the plugin stores hold, read for the owner's place on the owner's day.

mod answer;
mod forecasts;

use std::path::PathBuf;

use chrono::Timelike as _;
use prodrome_store::store::Replica as _;
use suzatary_base::persona::Persona;
use suzatary_services::weather::{Weather, WeatherError};
use suzatary_store::store::Reads as _;

use crate::frontier::frontier;
use crate::plugin_store::PluginStore;
pub use answer::{Answer, key};
pub use forecasts::Forecasts;

/// The weather store's reading schema, published with the plugin contract.
pub const SCHEMA: &str = include_str!("../../wit/schemas/weather.schema");

/// The union of the stores whose declared schema is a weather store's, for `[persona]`'s city.
#[derive(Debug)]
pub struct Stored {
    stores: Vec<PathBuf>,
    persona: Persona,
}

impl Stored {
    /// The weather over the stores at `roots`; an unwritten or non-weather store holds no answer.
    #[must_use]
    pub fn new(roots: Vec<PathBuf>, persona: Persona) -> Self {
        Self {
            stores: roots,
            persona,
        }
    }

    fn read(&self) -> Result<Forecasts, suzatary_store::store::StoreError> {
        let mut events = Vec::new();
        for root in &self.stores {
            let Some(store) = PluginStore::at(root).read()? else {
                continue;
            };
            if Forecasts::reads(store.inner().schema()) {
                events.extend(frontier(&store.nodes()?));
            }
        }
        Ok(Forecasts::of(&events))
    }
}

impl Weather for Stored {
    fn today(&self) -> Result<String, WeatherError> {
        let read = self
            .read()
            .map_err(|failed| WeatherError::Store(failed.to_string()))?;
        // The day and the hour are the owner's, not the box's.
        let instant = chrono::Utc::now().naive_utc();
        let zone = self.persona.zone;
        Ok(read.line(
            &self.persona.city,
            zone.day(instant),
            zone.wall(instant).hour(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use prodrome_data::event::Actor;
    use prodrome_data::literal::Datetime;
    use prodrome_declared::Declaration;
    use serde_json::json;
    use suzatary_services::weather::parse;
    use suzatary_store::store::learn;

    use super::*;

    /// wttr.in's shape, with one slot at noon that has `rain` percent chance of rain.
    fn payload(rain: &str) -> serde_json::Value {
        json!({"weather": [{"mintempC": "10", "maxtempC": "18", "hourly": [{
            "time": "1200", "tempC": "15", "chanceofrain": rain, "precipMM": "0.0",
            "weatherDesc": [{"value": "Cloudy"}]
        }]}]})
    }

    fn day(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).expect("a day")
    }

    #[test]
    fn the_newest_answer_for_a_day_is_the_one_read() {
        let dir = suzatary_testkit::scratch("weather-store");
        let root = dir.path().join("store");
        let schema = Declaration::admit(SCHEMA).expect("lawful");
        let begun = PluginStore::at(&root).begin(&schema).expect("begins");
        let actor = Actor::new("wttr").expect("an actor");
        for (minute, rain) in [(0, "10"), (15, "10"), (30, "80")] {
            let at = Datetime::new(2026, 12, 1, 9, minute, 0, 0).expect("an instant");
            let (hours, low_c, high_c) = parse(&payload(rain)).expect("reads");
            let event = Answer {
                low_c,
                high_c,
                hours,
            }
            .event(&schema, &key("Ada", day(1)), at, &actor)
            .expect("an event");
            learn(begun.store(), vec![event]).expect("learns");
        }
        drop(begun);
        let read = Stored::new(vec![root], Persona::default())
            .read()
            .expect("reads");
        let line = read.line("Ada", day(1), 8);
        assert!(line.contains("rain likely"), "{line}");
        assert!(!line.contains("disagree"), "{line}");
        assert!(read.line("Ada", day(2), 8).starts_with("no forecast"));
    }
}
