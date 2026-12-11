use prodrome_json::FromJson;
use serde::Serialize;
use suzatary_base::opaque::Opaque;
use suzatary_topics::wire::topics::AttachmentRow;
use ts_rs::TS;

/// What a draft keeps. A file is named by the hash of its bytes, which stay in the device's upload store.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct Question {
    pub(crate) text: String,
    pub(crate) references: Vec<String>,
    pub(crate) files: Vec<AttachmentRow>,
    /// Each of `files` as a turn holds it.
    #[ts(type = "unknown[]")]
    pub(crate) attachments: Vec<Opaque>,
}
