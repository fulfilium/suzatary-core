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
