use prodrome_data::literal::codec::{
    Constructor, Fields, Literal, Record, Sum, headed_constructors, read, record,
};
use prodrome_data::literal::{Call, ProdromeError, Value};
use serde::Serialize;
use suzatary_base::capability::Datetime;
use suzatary_record::record::Source;
use suzatary_record::todo::TodoFields;

/// A new todo and where it comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Addition {
    pub todo: String,
    #[serde(flatten)]
    pub fields: TodoFields,
    /// Left out of the JSON form, which only a model reads; the stored literal carries it.
    #[serde(skip)]
    pub from: Provenance,
}

/// What an added todo carries beyond its fields; every part is optional data, and the default
/// is a todo created today from no message, under no parent.
#[derive(Debug, Clone, PartialEq, Eq, Default, Literal)]
#[literal(crate = prodrome_data)]
pub struct Provenance {
    pub source: Option<Source>,
    /// The day it is created on, at midnight; `None` is the day it is built.
    pub created: Option<Datetime>,
    /// The todo it is a subtodo of: the parent's price gains a reference to it in the same act.
    pub parent: Option<String>,
}

const ADD: Constructor = (
    "Add",
    headed_constructors!(head: ["todo"], sums: [TodoFields::CONSTRUCTORS])[0].1,
);
/// An add with a [`Provenance`]: a shipped kind's fields are frozen, so it prints as a kind of
/// its own and every `Add` already stored reads as it did.
const ADD_FROM: Constructor = (
    "AddFrom",
    headed_constructors!(
        head: ["todo"],
        sums: [TodoFields::CONSTRUCTORS],
        tail: ["source", "created", "parent"],
    )[0]
    .1,
);

// By hand: the constructor says whether it has a provenance.
impl Sum for Addition {
    fn arm(&self) -> (Constructor, Vec<Value>) {
        let mut values = vec![self.todo.to_value()];
        values.extend(self.fields.values());
        let constructor = Self::CONSTRUCTORS[self.position()];
        if constructor == ADD_FROM {
            values.extend(self.from.values());
        }
        (constructor, values)
    }

    fn position(&self) -> usize {
        usize::from(self.from != Provenance::default())
    }

    fn from_arm(call: &mut Call) -> Result<Self, ProdromeError> {
        let from = if call.name == ADD_FROM.0 {
            Provenance::from_call(call)?
        } else {
            Provenance::default()
        };
        Ok(Self {
            todo: read(call, "todo", Literal::from_field)?,
            fields: TodoFields::from_call(call)?,
            from,
        })
    }
}

impl Literal for Addition {
    const CONSTRUCTORS: &'static [Constructor] = &[ADD, ADD_FROM];

    fn to_value(&self) -> Value {
        let (constructor, values) = self.arm();
        record(constructor, values)
    }

    fn from_value(value: Value) -> Result<Self, ProdromeError> {
        let mut fields = Fields::among(value, "Addition", Self::CONSTRUCTORS)?;
        Self::from_arm(fields.call())
    }
}
