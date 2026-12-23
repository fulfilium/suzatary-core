//! The upkeep chain's rows kept true to a reading (`conditions`): the one writer of every row the
//! box opens about its own state.

use std::collections::BTreeMap;
use suzatary_inbox::secretary::addition::{Addition, Provenance};
use suzatary_inbox::secretary::revision::Revision;

use prodrome_data::event::TodoId;
use serde::{Deserialize, Serialize};
use suzatary_base::escape::{Escaped, escape_markup, unescape_markup};
use suzatary_base::refusal::Refusal;
use suzatary_base::zone::Zone;
use suzatary_connect::deployment::Deployment;
use suzatary_inbox::secretary::changes::{Act, Changeset, Unapplied};
use suzatary_record::todo::{Patch, TodoFields, TodoPatch};
use suzatary_signatures::believed::{Believed, ChainSides as _};

use crate::secretary::conditions::{Reading, Row, Write, writes};
use crate::secretary::{Bound, WRITES_AS, gate, upkeep};

/// What is wrong with a broken condition, as its row says it: Typst markup, checked as any
/// write's is, so a reporter escapes what it did not write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    /// The row's action line.
    pub body: String,
    pub detail: String,
    /// A deadline the row takes when it is added.
    #[serde(default)]
    pub due: Option<Due>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Due {
    pub day: chrono::NaiveDate,
    /// What missing it costs.
    pub why: String,
}

impl Evidence {
    /// Evidence in plain words, each escaped as data.
    #[must_use]
    pub fn plain(body: &str, detail: &str, due: Option<Due>) -> Self {
        Self {
            body: escape_markup(body).as_str().to_owned(),
            detail: escape_markup(detail).as_str().to_owned(),
            due,
        }
    }
}

/// What a closed row does when its condition is read broken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnClosed {
    /// It opens again: the condition is about the box itself, so only its mending ends it.
    Reopens,
    /// It stays closed, whoever closed it: a person who closes it has answered it.
    Stays,
}

/// A row's words as the chain holds them.
struct Held {
    body: String,
    detail: String,
}

/// An instant as the owner reads it, the owner's zone named: `2026-10-01 05:00 UTC`.
pub(crate) fn on_the_owners_clock(zone: Zone, at: suzatary_health::health::Instant) -> String {
    let wall = suzatary_base::day::instant_text(zone.wall(at));
    format!("{wall} {}", zone.name())
}

/// The acts of `write`; `read` is what a completed row says and `when` the instant of the reading.
fn acts(id: &str, write: &Write<'_, Evidence>, read: &str, when: &str) -> Vec<Act> {
    let todo = id.to_owned();
    match write {
        Write::Add(evidence) => {
            let fields = TodoFields {
                body: evidence.body.clone(),
                rationale: String::new(),
                kind: "todo".to_owned(),
                category: String::new(),
                price: None,
                detail: evidence.detail.clone(),
                waiting_on: String::new(),
            };
            let due = evidence.due.as_ref().map(|due| Act::Moves {
                todo: todo.clone(),
                moves: String::new(),
                due: Patch::Set(due.day.to_string()),
                why: due.why.clone(),
            });
            let add = Act::Add(Addition {
                todo,
                fields,
                from: Provenance::default(),
            });
            std::iter::once(add).chain(due).collect()
        }
        Write::Say(evidence) => vec![Act::Update(Revision {
            todo,
            fields: TodoPatch {
                body: Patch::Set(evidence.body.clone()),
                detail: Patch::Set(evidence.detail.clone()),
                ..TodoPatch::default()
            },
        })],
        Write::Reopen(evidence) => {
            // A note is prose; markup that is more than escaped prose is quoted as it stands.
            let body = unescape_markup(&Escaped::from_chain(evidence.body.as_str()))
                .unwrap_or_else(|_| evidence.body.clone());
            vec![Act::Reopen {
                todo,
                note: format!("Broken again: {body} Read {when}."),
            }]
        }
        Write::Complete => vec![Act::Complete {
            todo,
            note: format!("{read} Read {when}."),
        }],
    }
}

/// Write `reading` to the upkeep chain as the secretary and answer what was written; a deployment
/// with no `[upkeep]` writes nothing.
pub fn keep<'r>(
    chains: &[Bound<'_>],
    deployment: &Deployment,
    reading: &'r Reading<Evidence>,
    on_closed: OnClosed,
) -> Result<Vec<(String, Write<'r, Evidence>)>, Refusal> {
    let Some(bound) = upkeep(chains, deployment)? else {
        return Ok(Vec::new());
    };
    let (caps, policy) = (&bound.caps, bound.policy);
    let sides = caps.chain.sides()?;
    let believed = Believed::of(&sides, caps.clock.now(), &policy.untrusted)
        .map_err(|failed| Refusal::internal(failed.to_string()))?;
    let row = |todo: &TodoId| {
        let record = believed.record(todo)?;
        let held = Held {
            body: record.payload.body.as_str().to_owned(),
            detail: record.payload.detail.as_str().to_owned(),
        };
        let row = if believed.is_open(todo) {
            Row::Open(held)
        } else {
            Row::Closed(held)
        };
        Some((todo.as_str().to_owned(), row))
    };
    let named = reading.said.keys().filter_map(|id| TodoId::new(id).ok());
    let covered = believed
        .content
        .keys()
        .filter(|todo| reading.covers(todo.as_str()));
    let rows: BTreeMap<String, Row<Held>> = named
        .filter_map(|todo| row(&todo))
        .chain(covered.filter_map(row))
        .collect();
    let mut written = writes(reading, &rows, |held, evidence| {
        held.body == evidence.body && held.detail == evidence.detail
    });
    match on_closed {
        OnClosed::Reopens => {}
        OnClosed::Stays => written.retain(|(id, _)| !matches!(rows.get(id), Some(Row::Closed(_)))),
    }
    let now = prodrome_data::instant::instant_of(caps.clock.now());
    let when = on_the_owners_clock(deployment.zone, now);
    let acts: Vec<Act> = written
        .iter()
        .flat_map(|(id, write)| acts(id, write, &reading.read, &when))
        .collect();
    let Ok(changeset) = Changeset::new(policy.name.as_str(), acts) else {
        return Ok(written);
    };
    gate::apply(caps, policy, deployment.zone, &changeset, WRITES_AS).map_err(|unapplied| {
        match unapplied {
            Unapplied::Refused(refusal) | Unapplied::Appending(refusal) => refusal,
        }
    })?;
    Ok(written)
}
