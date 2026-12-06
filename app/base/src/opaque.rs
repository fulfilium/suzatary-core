//! A JSON value that no type here reads into fields: an attachment as an upload answered it, a
//! term as the wire prints it.

use prodrome_json::{At, FromJson, Number, Refused, Shape};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Opaque(pub Value);

impl std::ops::Deref for Opaque {
    type Target = Value;

    fn deref(&self) -> &Value {
        &self.0
    }
}

/// `value` read as `T`, as the box's text of it would be: the one door for a value that a page
/// kept on the device.
///
/// # Errors
/// A value of another shape than `T`.
pub fn typed<T: FromJson>(value: &Value) -> Result<T, Refused> {
    prodrome_json::from_str(&value.to_string())
}

impl FromJson for Opaque {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        value(at).map(Opaque)
    }
}

/// Where a key is given twice, the map holds the last value, as `serde_json`'s does.
fn value(at: At<'_>) -> Result<Value, Refused> {
    Ok(match at.shape() {
        Shape::Null => Value::Null,
        Shape::Boolean => Value::Bool(at.boolean()?),
        Shape::Integer | Shape::Number => match at.number()? {
            Number::Unsigned(n) => Value::from(n),
            Number::Negative(n) => Value::from(n),
            Number::Float(x) => Value::from(x),
        },
        Shape::String => Value::String(at.str()?.to_owned()),
        Shape::Array => Value::Array(
            at.array()?
                .items()
                .enumerate()
                .map(|(index, item)| item.item::<Opaque>(index).map(|o| o.0))
                .collect::<Result<_, _>>()?,
        ),
        Shape::Object => {
            let mut map = Map::new();
            for (key, member) in at.object()?.members() {
                let key = key.str()?;
                map.insert(key.to_owned(), member.read::<Opaque>()?.0);
            }
            Value::Object(map)
        }
        // `shape` names no value by these two.
        Shape::Char | Shape::Variant => return Err(at.expected(Shape::Object)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn values() -> impl Strategy<Value = Value> {
        let leaf = prop_oneof![
            Just(Value::Null),
            any::<bool>().prop_map(Value::Bool),
            any::<i64>().prop_map(Value::from),
            any::<u64>().prop_map(Value::from),
            any::<f64>().prop_filter_map("finite", |x| serde_json::Number::from_f64(x)
                .map(Value::Number)),
            ".*".prop_map(Value::String),
        ];
        leaf.prop_recursive(4, 48, 6, |inner| {
            prop_oneof![
                prop::collection::vec(inner.clone(), 0..6).prop_map(Value::Array),
                prop::collection::btree_map(".*", inner, 0..6)
                    .prop_map(|map| Value::Object(map.into_iter().collect())),
            ]
        })
    }

    proptest! {
        /// A device keeps a value as serde printed it, and the page reads back that value. serde's
        /// own read of a long float can differ in the last bit, so the law names the value, not it.
        #[test]
        fn the_tape_reads_the_value_serde_printed(value in values()) {
            let text = serde_json::to_string(&value).expect("a value prints");
            let read: Opaque = prodrome_json::from_str(&text).expect("a printed value reads");
            prop_assert_eq!(read.0, value);
        }
    }
}
