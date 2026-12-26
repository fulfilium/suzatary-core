//! The messages and files a conversation read: the only holders a held value it proposes to send
//! may come from.

use std::collections::BTreeSet;

use serde_json::Value;

use suzatary_conversations::secretary::model::Turn;
use suzatary_conversations::secretary::store::Stored;
use suzatary_conversations::secretary::tool_name::ToolName;
use suzatary_conversations::secretary::verb_name::VerbName;
use suzatary_held::attachment::AttachmentId;
use suzatary_held::enclosed::Enclosed;
use suzatary_held::held_value::{Handle, HeldFile, Holder};
use suzatary_held::secretary::attachment_source::AttachmentSource;

/// The notmuch ids of every message a `show`, a `search` or a reference the person pointed at
/// answered in a conversation, by the answers' `id` fields, and the source of every file a
/// file reader answered, by the `source` field the reader writes. The files its turns keep are
/// `copies`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadHolders {
    messages: BTreeSet<String>,
    files: Vec<HeldFile>,
    copies: Vec<Enclosed>,
}

impl ReadHolders {
    #[must_use]
    pub fn of(stored: &Stored) -> Self {
        let mut read = Self::default();
        for said in &stored.turns {
            let (verb, answer) = match &said.turn {
                Turn::Tool {
                    verb,
                    answer,
                    files,
                    ..
                } => {
                    read.copies.extend(files.iter().cloned());
                    (verb, answer)
                }
                Turn::Person { .. }
                | Turn::Model { .. }
                | Turn::Act { .. }
                | Turn::Erased { .. } => continue,
            };
            let Ok(value) = serde_json::from_str::<Value>(answer) else {
                continue;
            };
            match verb {
                ToolName::Verb(VerbName::Show | VerbName::Search) | ToolName::Reference => {
                    named(&value, &mut read.messages);
                }
                ToolName::Verb(
                    VerbName::Attachments | VerbName::DriveRead | VerbName::UploadRead,
                ) => {
                    if let Some(file) = value
                        .get(crate::secretary::verb_answer::SOURCE)
                        .and_then(|source| {
                            serde_json::from_value::<AttachmentSource>(source.clone()).ok()
                        })
                        .and_then(|source| HeldFile::try_from(source).ok())
                    {
                        read.files.push(file);
                    }
                }
                ToolName::Verb(_) | ToolName::Unlisted(_) => {}
            }
        }
        read
    }

    /// Whether the holder of the value or file `handle` names was read.
    #[must_use]
    pub fn holds(&self, handle: &Handle) -> bool {
        match handle {
            Handle::Value(place) => match place.holder() {
                Holder::Message(message) => self.reads(message),
                Holder::File(file) => self.reads_file(file),
            },
            Handle::File(file) => self.reads_file(file),
        }
    }

    #[must_use]
    pub(crate) fn reads_file(&self, file: &HeldFile) -> bool {
        match file {
            HeldFile::Kept { id } => self.copy(id).is_some(),
            HeldFile::Mail { .. } | HeldFile::Drive { .. } | HeldFile::Upload { .. } => {
                self.files.contains(file)
            }
        }
    }

    /// The file `id` as a turn of the conversation keeps it.
    #[must_use]
    pub(crate) fn copy(&self, id: &AttachmentId) -> Option<&Enclosed> {
        self.copies.iter().find(|copy| copy.id == *id)
    }

    /// Whether the message `message`, a notmuch id, was read.
    #[must_use]
    pub fn reads(&self, message: &str) -> bool {
        self.messages.contains(message)
    }
}

/// Every `id` field of `value`: the notmuch id a mail answer names each message by. A
/// placeholder in an answer's text marks nothing read, since a Drive file or a web page may hold
/// one typed by anyone.
fn named(value: &Value, read: &mut BTreeSet<String>) {
    match value {
        Value::Object(fields) => {
            for (key, field) in fields {
                if let (true, Value::String(id)) = (key == "id", field) {
                    read.insert(id.clone());
                }
                named(field, read);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| named(item, read)),
        Value::String(_) | Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}
