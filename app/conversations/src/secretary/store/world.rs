//! The turns the conversation tests say.

use crate::secretary::model::{ToolCall, Turn};

pub fn person(text: &str) -> Turn {
    Turn::Person {
        text: text.to_owned(),
        references: Vec::new(),
        attachments: Vec::new(),
    }
}

pub fn reply(text: &str) -> Turn {
    Turn::Model {
        text: text.to_owned(),
        calls: Vec::new(),
    }
}

pub fn calling(verb: &str) -> Turn {
    Turn::Model {
        text: String::new(),
        calls: vec![ToolCall {
            verb: verb.into(),
            args: std::collections::BTreeMap::new(),
        }],
    }
}
