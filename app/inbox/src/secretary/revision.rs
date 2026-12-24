use prodrome_data::literal::codec::Literal;
use serde::Serialize;
use suzatary_record::todo::TodoPatch;

/// A change to one todo: only what is named changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Literal)]
#[literal(crate = prodrome_data)]
pub struct Revision {
    pub todo: String,
    #[serde(flatten)]
    #[literal(sum)]
    pub fields: TodoPatch,
}
