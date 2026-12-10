//! `suzatary weather`: the one line the briefing reads, from the weather store, which carries
//! any warning about an untrusted feed, since nobody sees stderr. `suzatary plugin sync` writes
//! the store from wttr.in, the one source so far.

use std::path::Path;
use std::time::Duration;

use prodrome_data::event::Actor;
use prodrome_data::instant::instant_of;
use prodrome_data::literal::Datetime;
use suzatary_io_access::http::Ureq;
use suzatary_io_chains::plugin_store::PluginStore;
use suzatary_io_chains::weather::{Answer, SCHEMA, key};
use suzatary_services::weather::{Weather as _, WeatherError, parse};
use suzatary_store::store::{Learnt, learn};

use crate::instance::{self, Instance};

pub fn run(path: &Path) -> anyhow::Result<()> {
    let instance = instance::Instance::open(path)?;
    println!("{}", instance.weather().today()?);
    Ok(())
}

/// Fetch today's forecast for `[persona]`'s city and learn it into the weather store.
///
/// # Errors
/// The feed unreachable or unreadable, or the store's refusal.
pub fn sync(instance: &Instance, now: Datetime) -> Result<Learnt, String> {
    let persona = &instance.persona;
    let day = persona.zone.day(instant_of(now));
    let fetched =
        suzatary_io_sources::weather::fetch(&Ureq::new(), &persona.city, Duration::from_secs(20))
            .and_then(|payload| parse(&payload))
            .map(|(hours, low_c, high_c)| Answer {
                low_c,
                high_c,
                hours,
            })
            .map_err(|failed: WeatherError| failed.to_string())?;
    let schema = prodrome_declared::Declaration::admit(SCHEMA).map_err(|why| why.to_string())?;
    let actor = Actor::new("wttr").map_err(|why| why.to_string())?;
    let event = fetched
        .event(&schema, &key(&persona.city, day), now, &actor)
        .map_err(|why| why.to_string())?;
    let begun = PluginStore::at(instance.weather_store())
        .begin(&schema)
        .map_err(|why| why.to_string())?;
    learn(begun.store(), vec![event]).map_err(|why| why.to_string())
}
