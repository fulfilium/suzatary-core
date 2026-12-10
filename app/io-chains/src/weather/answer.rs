//! One answer: what a source said of a place's forecast for one local day, as the store holds it
//! (an event of `app/wit/schemas/weather.schema`).

use chrono::NaiveDate;
use prodrome_data::event::Actor;
use prodrome_data::literal::{Datetime, Finite, ProdromeError, Value};
use prodrome_data::schema::Schema as _;
use prodrome_declared::{Datum, Declaration, Declared};

use suzatary_services::weather::{Hour, WeatherError};

/// A day's range and slots; a newer answer replaces the whole of an older one.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub low_c: i32,
    pub high_c: i32,
    pub hours: Vec<Hour>,
}

/// The registers a weather store has, each written by the field of its name.
pub(super) const REGISTERS: [&str; 7] = [
    "descs",
    "high_c",
    "hours",
    "low_c",
    "precip_mm",
    "rain_pct",
    "temps_c",
];

/// The key an answer is stored under.
#[must_use]
pub fn key(place: &str, day: NaiveDate) -> String {
    format!("{place}/{day}")
}

fn written<'e>(event: &'e Declared, field: &'static str) -> Result<&'e Datum, WeatherError> {
    (event.schema().register(field))
        .and_then(|slot| event.written(slot))
        .ok_or(WeatherError::Unreadable(field))
}

fn integer(event: &Declared, field: &'static str) -> Result<i32, WeatherError> {
    match written(event, field)? {
        Datum::Integer(int) => i32::try_from(*int).map_err(|_| WeatherError::Unreadable(field)),
        _ => Err(WeatherError::Unreadable(field)),
    }
}

/// A list field's cells, each read by `cell`.
fn column<'e, T>(
    event: &'e Declared,
    field: &'static str,
    cell: impl Fn(&'e Datum) -> Option<T>,
) -> Result<Vec<T>, WeatherError> {
    let Datum::List(cells) = written(event, field)? else {
        return Err(WeatherError::Unreadable(field));
    };
    cells
        .iter()
        .map(|datum| cell(datum).ok_or(WeatherError::Unreadable(field)))
        .collect()
}

fn count(datum: &Datum) -> Option<u32> {
    match datum {
        Datum::Integer(int) => u32::try_from(*int).ok(),
        _ => None,
    }
}

impl Answer {
    /// The answer an event says, with its key.
    pub(super) fn of(event: &Declared) -> Result<(String, Self), WeatherError> {
        let hours = column(event, "hours", count)?;
        let temps = column(event, "temps_c", |datum| match datum {
            Datum::Integer(int) => i32::try_from(*int).ok(),
            _ => None,
        })?;
        let rain = column(event, "rain_pct", count)?;
        let precip = column(event, "precip_mm", |datum| match datum {
            Datum::Real(real) => Some(real.get()),
            _ => None,
        })?;
        let descs = column(event, "descs", |datum| match datum {
            Datum::Text(text) => Some(text.clone()),
            _ => None,
        })?;
        let slots = hours.len();
        if [temps.len(), rain.len(), precip.len(), descs.len()] != [slots; 4] {
            return Err(WeatherError::Unreadable("slot lists of different lengths"));
        }
        let hours = (0..slots)
            .map(|at| Hour {
                hour: hours[at],
                temp_c: temps[at],
                rain_pct: rain[at],
                precip_mm: precip[at],
                desc: descs[at].clone(),
            })
            .collect();
        let answer = Self {
            low_c: integer(event, "low_c")?,
            high_c: integer(event, "high_c")?,
            hours,
        };
        Ok((event.key().as_ref().to_owned(), answer))
    }

    /// The event that learns this answer under `key`.
    pub fn event(
        &self,
        schema: &Declaration,
        key: &str,
        at: Datetime,
        actor: &Actor,
    ) -> Result<Declared, ProdromeError> {
        let column = |cell: &dyn Fn(&Hour) -> Result<Value, ProdromeError>| {
            self.hours
                .iter()
                .map(cell)
                .collect::<Result<Vec<_>, _>>()
                .map(Value::Tuple)
        };
        let fields = [
            ("forecast", Value::str(key)),
            ("at", Value::Datetime(at)),
            ("actor", Value::str(actor.as_str())),
            ("low_c", Value::int(i64::from(self.low_c))),
            ("high_c", Value::int(i64::from(self.high_c))),
            ("hours", column(&|h| Ok(Value::int(i64::from(h.hour))))?),
            ("temps_c", column(&|h| Ok(Value::int(i64::from(h.temp_c))))?),
            (
                "rain_pct",
                column(&|h| Ok(Value::int(i64::from(h.rain_pct))))?,
            ),
            // `+ 0.0` reads a feed's `-0.0` as the zero a real prints.
            (
                "precip_mm",
                column(&|h| Finite::new(h.precip_mm + 0.0).map(Value::Float))?,
            ),
            ("descs", column(&|h| Ok(Value::str(&h.desc)))?),
        ];
        Declared::from_value(
            schema,
            &Value::call(
                "Learned",
                fields
                    .into_iter()
                    .map(|(name, value)| (name.to_owned(), value))
                    .collect(),
            ),
        )
    }
}
