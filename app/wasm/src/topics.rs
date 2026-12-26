//! The topics as a page reads and writes them; the box plans with the same functions, so a tab
//! writing offline writes what the box would write holding the same objects.

use prodrome_data::event::{Actor, canonical};
use suzatary_base::topic_target::Target;
use suzatary_topics::secretary::topics::provenance::Owner;
use suzatary_topics::secretary::topics::reading::AliasEvent;
use suzatary_topics::secretary::topics::reading::MembershipEvent;
use suzatary_topics::secretary::topics::reading::Reading;
use suzatary_topics::secretary::topics::topic::Topic;
use suzatary_topics::secretary::topics::write::{Planned, Write};
use suzatary_topics::wire::topics::TopicWrite;
use wasm_bindgen::prelude::*;

use crate::decision::{Chose, Decision};
use crate::lifecycle::instant;
use crate::{json, parsed, refused};

crate::object_rows::objects_store!(Memberships = MembershipEvent, written);
crate::object_rows::objects_store!(TopicAliases = AliasEvent, written);

#[wasm_bindgen]
pub struct TopicReading(pub(crate) Reading);

#[wasm_bindgen]
impl TopicReading {
    #[wasm_bindgen(constructor)]
    pub fn new(memberships: &Memberships, aliases: &TopicAliases) -> Result<TopicReading, JsError> {
        let memberships = memberships.0.reading()?.read().map_err(refused)?;
        let aliases = aliases.0.reading()?.read().map_err(refused)?;
        suzatary_topics::secretary::topics::reading::of(memberships.nodes, aliases.nodes)
            .map(Self)
            .map_err(|several| refused(several.to_string()))
    }

    /// The topics in use, the most rounds first, each with the names in dispute for it.
    pub fn bar(&self) -> Result<String, JsError> {
        json(&suzatary_topics::secretary::topics::reading::bar(&self.0))
    }

    /// The events, printed as a JSON array, that make the reading hold `write`, a JSON
    /// `{type: "Add" | "Remove", target, topic}` or `{type: "Rename", from, to}`: none where it
    /// already does.
    pub fn plan(&self, write: &str, at: &str, actor: &str) -> Result<String, JsError> {
        self.planned(&parsed("a topic write", write)?, at, actor)
    }

    /// The events, printed as a JSON array, the topic write `decision` still needs over this
    /// reading: none where it already holds.
    pub fn spell(&self, decision: &str) -> Result<String, JsError> {
        let Decision { at, actor, chose } = parsed("a decision", decision)?;
        let Chose::Topic { write } = chose else {
            return Err(refused("this decision writes no topic"));
        };
        self.planned(&write, &at, &actor)
    }
}

impl TopicReading {
    pub(crate) fn planned(
        &self,
        write: &TopicWrite,
        at: &str,
        actor: &str,
    ) -> Result<String, JsError> {
        let (at, actor) = (instant(at)?, owner_of(actor)?);
        match write_of(write)?.plan(&self.0, at, &actor) {
            Planned::Memberships(events) => json(&events.iter().map(canonical).collect::<Vec<_>>()),
            Planned::Aliases(events) => json(&events.iter().map(canonical).collect::<Vec<_>>()),
        }
    }
}

/// `asked`, with each target and topic read.
pub(crate) fn write_of(asked: &TopicWrite) -> Result<Write, JsError> {
    Ok(match asked {
        TopicWrite::Add { target, topic } => Write::Add {
            target: target_of(target)?,
            topic: topic_of(topic)?,
        },
        TopicWrite::Remove { target, topic } => Write::Remove {
            target: target_of(target)?,
            topic: topic_of(topic)?,
        },
        TopicWrite::Rename { from, to } => Write::Rename {
            from: topic_of(from)?,
            to: topic_of(to)?,
        },
    })
}

/// `text`, a JSON array of topics, each through [`Topic::new`].
pub(crate) fn topics_of(text: &str) -> Result<std::collections::BTreeSet<Topic>, JsError> {
    let named: Vec<String> = parsed("topics", text)?;
    named.into_iter().map(|name| topic_of(&name)).collect()
}

fn target_of(text: &str) -> Result<Target, JsError> {
    text.parse()
        .map_err(|e: suzatary_base::topic_target::NotATarget| refused(e.to_string()))
}

fn topic_of(text: &str) -> Result<Topic, JsError> {
    Topic::new(text).map_err(|e| refused(e.to_string()))
}

pub(crate) fn owner_of(text: &str) -> Result<Owner, JsError> {
    let actor = Actor::new(text).map_err(|e| refused(format!("actor: {e}")))?;
    Owner::new(actor).map_err(|e| refused(e.to_string()))
}
