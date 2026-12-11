//! The question a person is writing: what a draft keeps, and what another device is handed.

use prodrome_json::FromJson;
use serde::Serialize;
use suzatary_base::opaque::Opaque;
use suzatary_topics::wire::topics::AttachmentRow;
use ts_rs::TS;

/// The words, the references the question names and the files attached to it. A file is named by
/// the hash of its bytes; the bytes stay in the device's upload store until the box has them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct Question {
    pub(crate) text: String,
    pub(crate) references: Vec<String>,
    pub(crate) files: Vec<AttachmentRow>,
    /// Each of `files` as a turn holds it, in the same order.
    #[ts(type = "unknown[]")]
    pub(crate) attachments: Vec<Opaque>,
}
