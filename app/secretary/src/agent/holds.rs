use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::agent::Agent;
use crate::verb::Surface;
use suzatary_base::chains::ChainPolicy;
use suzatary_base::refusal::Refusal;
use suzatary_base::writer::Writer;
use suzatary_base::zone::Zone;
use suzatary_digest::secretary::shown_record::{ShownRecord, Shows};
use suzatary_inbox::secretary::changes::Act;

use super::Says;

/// The arguments of `todo_add` that name its todo.
pub trait Named: DeserializeOwned + JsonSchema {
    /// The id of the todo to add.
    ///
    /// # Errors
    /// [`Refusal::bad_request`] for arguments that name no todo, or two.
    fn todo_id(self) -> Result<String, Refusal>;
}

/// A surface whose calls hold the agent's record and the chain they named, so a verb both the
/// triage agent and the secretary hold is one implementation over it: the record is a value the
/// call hands the verb, and whatever else the surface's record holds the verb never sees.
pub trait Holds: Surface<Answer: From<Value>> {
    const WRITES_AS: Writer;
    /// What this surface's model is told each shared verb does.
    const SAYS: Says;
    /// What a writing verb takes beside its act: the reasons for the card it may file.
    type Filing: DeserializeOwned + JsonSchema;
    /// How `todo_add` says which todo it adds.
    type Name: Named;
    fn agent<'a>(call: &Self::Call<'a>) -> Agent<'a>;
    /// Which parts of the record this surface's model reads in words.
    type Shows: Shows;
    /// The record of the conversations, as this surface's model may read it.
    fn record(call: &Self::Call<'_>) -> Result<ShownRecord<Self::Shows>, Refusal>;
    fn chain<'a>(call: &Self::Call<'a>) -> &'a ChainPolicy;
    fn zone(call: &Self::Call<'_>) -> Zone;
    /// Perform or file `acts`, in order, on the call's chain, as this surface writes.
    fn write(call: &Self::Call<'_>, acts: Vec<Act>, filing: Self::Filing)
    -> Result<Value, Refusal>;
}
