use prodrome_json::FromJson;
use ts_rs::TS;

/// Whether a held question's answer may be behind the box.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
pub struct Behind {
    /// Why the last ask failed, or `None` while one is long on its way.
    pub why: Option<String>,
    /// Epoch milliseconds.
    #[ts(type = "number")]
    pub since: i64,
}
