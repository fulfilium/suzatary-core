use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromJson, TS)]
pub struct FailedChain {
    pub chain: String,
    pub why: String,
}

/// A sum, because the tab branches on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum RefusalKind {
    /// Held and named, with everything resting on it.
    Final,
    /// Posted again; taken once its device is trusted and it is signed.
    Trust,
    /// Posted again; taken once what it waits for arrives (the box's clock, a missing parent).
    Later,
    /// Sealed under older redaction rules: held like a final refusal until a reload seals it anew.
    Outdated,
}
