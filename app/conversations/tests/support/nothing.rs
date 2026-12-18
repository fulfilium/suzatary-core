//! The inert model and its sessions: test support, never production.

use suzatary_base::capability::Nothing;

use crate::secretary::model::{Conversation, Model, ModelError, Pick, Picker, Reply};

impl Model for Nothing {
    fn name(&self) -> String {
        "nothing".to_owned()
    }
    fn streamed(
        &self,
        _conversation: &Conversation,
        _tools: &serde_json::Value,
        _on_delta: &dyn Fn(&str),
        _halt: &crate::secretary::model::Halt,
    ) -> Result<Reply, ModelError> {
        Ok(Reply::parse(""))
    }
}

impl Picker for Nothing {
    fn pick(&self) -> Pick<'_> {
        Box::new(self)
    }
}
