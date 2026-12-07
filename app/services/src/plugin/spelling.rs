//! A value of the table a setup writes, as the bundle spells it: texts, lists and tables, with a
//! `{blank}` in a text for the option the owner chose.

use std::collections::BTreeMap;

use toml::Value;

use suzatary_health::health::plugin::ManifestError;

/// Texts, lists and tables only, so a spelling compares by `Eq`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Spelling {
    Text(String),
    List(Vec<Spelling>),
    Map(BTreeMap<String, Spelling>),
}

impl Spelling {
    /// # Errors
    /// [`ManifestError::SetupKey`] naming a number, a flag or a date, which no table of a
    /// manifest holds.
    pub(super) fn parse(value: Value) -> Result<Self, ManifestError> {
        match value {
            Value::String(text) => Ok(Spelling::Text(text)),
            Value::Array(values) => values
                .into_iter()
                .map(Spelling::parse)
                .collect::<Result<_, _>>()
                .map(Spelling::List),
            Value::Table(table) => Self::map(table),
            other @ (Value::Integer(_)
            | Value::Float(_)
            | Value::Boolean(_)
            | Value::Datetime(_)) => Err(ManifestError::SetupKey(other.to_string())),
        }
    }

    pub(super) fn map(table: toml::Table) -> Result<Self, ManifestError> {
        table
            .into_iter()
            .map(|(key, value)| Spelling::parse(value).map(|value| (key, value)))
            .collect::<Result<_, _>>()
            .map(Spelling::Map)
    }

    /// The value with `{blank}` in each text replaced by `option`.
    pub(super) fn filled(&self, blank: &str, option: &str) -> Value {
        match self {
            Spelling::Text(text) => Value::String(text.replace(&format!("{{{blank}}}"), option)),
            Spelling::List(values) => {
                Value::Array(values.iter().map(|v| v.filled(blank, option)).collect())
            }
            Spelling::Map(map) => Value::Table(
                map.iter()
                    .map(|(key, value)| (key.clone(), value.filled(blank, option)))
                    .collect(),
            ),
        }
    }
}
