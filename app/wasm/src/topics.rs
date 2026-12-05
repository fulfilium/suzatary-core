//! The topics as a page reads and writes them; the box plans with the same functions, so a tab
//! writing offline writes what the box would write holding the same objects.

use prodrome_data::event::{Actor, canonical};
use prodrome_data::instant::datetime_of;
use prodrome_data::literal::Datetime;
use prodrome_wasm_exports::wire::parse_instant;
use suzatary_base::topic_target::Target;
use suzatary_topics::secretary::topics::provenance::Owner;
use suzatary_topics::secretary::topics::reading::AliasEvent;
use suzatary_topics::secretary::topics::reading::MembershipEvent;
use suzatary_topics::secretary::topics::reading::Reading;
use suzatary_topics::secretary::topics::topic::Topic;
use suzatary_topics::secretary::topics::write::{Planned, Write};
use wasm_bindgen::prelude::*;

use crate::{json, refused};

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
        let write = write_of(write)?;
        let (at, actor) = (at_of(at)?, owner_of(actor)?);
        match write.plan(&self.0, at, &actor) {
            Planned::Memberships(events) => json(&events.iter().map(canonical).collect::<Vec<_>>()),
            Planned::Aliases(events) => json(&events.iter().map(canonical).collect::<Vec<_>>()),
        }
    }
}

#[derive(serde::Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
enum Asked {
    Add { target: String, topic: String },
    Remove { target: String, topic: String },
    Rename { from: String, to: String },
}

fn write_of(text: &str) -> Result<Write, JsError> {
    let asked: Asked =
        serde_json::from_str(text).map_err(|e| refused(format!("a topic write: {e}")))?;
    Ok(match asked {
        Asked::Add { target, topic } => Write::Add {
            target: target_of(&target)?,
            topic: topic_of(&topic)?,
        },
        Asked::Remove { target, topic } => Write::Remove {
            target: target_of(&target)?,
            topic: topic_of(&topic)?,
        },
        Asked::Rename { from, to } => Write::Rename {
            from: topic_of(&from)?,
            to: topic_of(&to)?,
        },
    })
}

/// Why `text` is not a topic, in the rule it breaks, or `undefined` for a topic.
#[wasm_bindgen]
#[must_use]
pub fn topic_refusal(text: &str) -> Option<String> {
    Topic::new(text).err().map(|e| e.to_string())
}

/// `text`, a JSON array of topics, each through [`Topic::new`].
pub(crate) fn topics_of(text: &str) -> Result<std::collections::BTreeSet<Topic>, JsError> {
    let named: Vec<String> =
        serde_json::from_str(text).map_err(|e| refused(format!("topics: {e}")))?;
    named.into_iter().map(|name| topic_of(&name)).collect()
}

fn target_of(text: &str) -> Result<Target, JsError> {
    text.parse()
        .map_err(|e: suzatary_base::topic_target::NotATarget| refused(e.to_string()))
}

fn topic_of(text: &str) -> Result<Topic, JsError> {
    Topic::new(text).map_err(|e| refused(e.to_string()))
}

fn at_of(text: &str) -> Result<Datetime, JsError> {
    let at = parse_instant("at", text).map_err(refused)?;
    datetime_of(at).map_err(|e| refused(format!("at: {e}")))
}

fn owner_of(text: &str) -> Result<Owner, JsError> {
    let actor = Actor::new(text).map_err(|e| refused(format!("actor: {e}")))?;
    Owner::new(actor).map_err(|e| refused(e.to_string()))
}
