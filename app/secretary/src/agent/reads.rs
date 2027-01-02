//! The verbs that only look.

use prodrome_data::event::TodoId;
use prodrome_fpl::fpl;
use prodrome_reading::groups::Groups;
use prodrome_todo::group::Referent;
use serde_json::{Value, json};
use suzatary_record::record::{ChainEvent, EventKind, TodoEvent};
use suzatary_record::role::SITUATION;
use suzatary_signatures::believed::Believed;
use suzatary_signatures::believed::ChainSides as _;

use super::events_of;
use crate::agent::Agent;
use suzatary_base::capability::{Manual, Manuals};
use suzatary_base::chains::ChainPolicy;
use suzatary_base::refusal::{Refusal, shown};
use suzatary_base::term_json::to_json;
use suzatary_base::zone::{Moment, Zone};
use suzatary_connect::deployment::Deployment;
use suzatary_digest::secretary::shown_record::OwnersRecord;
use suzatary_lines::timings;
use suzatary_memory::secretary::memory::Memory;
use suzatary_store::store::Reads;
use suzatary_todo::held::Held;
use suzatary_todo::one_store;
use suzatary_todo::todos::{self, OpenTodo};
use suzatary_todo::wire::todo::Fulfillment;

pub(crate) fn list_open_todos(
    caps: &Agent<'_>,
    chain: &ChainPolicy,
    zone: Zone,
) -> Result<Value, Refusal> {
    let (open, groups) = open(caps, chain)?;
    let now = caps.clock.now();
    let sides = caps.chain.sides()?;
    let read = prodrome_reading::view::read_with(
        &sides.0,
        &sides.1,
        now,
        &chain.untrusted,
        &fpl::Stores::new(),
    )
    .map_err(|e| Refusal::internal(e.to_string()))?;
    let works = suzatary_record::moves::shown(
        &read.entries,
        &read.entries,
        Moment { at: now, zone },
        &read.set,
    )
    .map_err(|e| Refusal::internal(e.to_string()))?;
    let moves = |todo: &TodoId| -> Vec<Vec<String>> {
        let works = works.get(todo).into_iter().flatten();
        works.map(suzatary_record::wire::Work::lines).collect()
    };
    Ok(Value::Array(
        open.iter()
            .map(|t| {
                json!({
                    "id": t.id.as_str(),
                    "kind": t.kind,
                    "groups": groups
                        .groups_of(&one_store::at(&t.id))
                        .map(|(_, above)| above.as_str())
                        .collect::<Vec<_>>(),
                    "priority": t.priority,
                    // What the todo does for its goals: one list of lines, several in a conflict.
                    "moves": moves(&t.id),
                    "body": t.body,
                    // In `evaluate`'s input grammar, so a row can be handed straight back.
                    "spec": t.spec.as_ref().map_or(Value::Null, to_json),
                    "waiting_on": t.waiting_on,
                    "authored_by": t.authored_by,
                })
            })
            .collect(),
    ))
}

fn open(caps: &Agent<'_>, chain: &ChainPolicy) -> Result<(Vec<OpenTodo>, Groups), Refusal> {
    let open = todos::open_todos(&*caps.chain.sides()?, caps.clock.now(), &chain.untrusted)?;
    let groups = one_store::groups(
        open.iter()
            .filter_map(|todo| Some((todo.id.clone(), todo.spec.as_ref()?))),
    );
    Ok((open, groups))
}

/// What `context` lists of the open components: `id: words` for each, the root first, and under
/// it each situation it holds as `  id: words — level, last reason: …`.
pub(crate) fn open_groups(caps: &Agent<'_>, chain: &ChainPolicy) -> Result<Vec<String>, Refusal> {
    let (open, groups) = open(caps, chain)?;
    let sides = caps.chain.sides()?;
    let now = caps.clock.now();
    let find = |id: &TodoId| open.iter().find(|todo| todo.id == *id);
    let situation = |id: &TodoId| {
        let todo = find(id).filter(|todo| todo.kind == SITUATION)?;
        let reason = todos::current(&sides.0, now, id.as_str())
            .map(|record| record.payload.rationale.join(" "))
            .unwrap_or_default();
        Some(format!(
            "  {}: {} — {}, last reason: {reason}",
            id.as_str(),
            todo.body,
            todo.priority.as_deref().unwrap_or("no level"),
        ))
    };
    Ok(one_store::walked(&groups)
        .iter()
        .filter_map(find)
        .flat_map(|component| {
            let held = groups
                .group(&one_store::at(&component.id))
                .map(prodrome_todo::group::Group::edges);
            std::iter::once(format!("{}: {}", component.id.as_str(), component.body)).chain(
                held.into_iter()
                    .flatten()
                    .filter_map(|edge| match &edge.member {
                        Referent::Here(todo) => situation(todo),
                        Referent::In { .. } => None,
                    }),
            )
        })
        .collect())
}

/// The most `context` spends on the manual and the vocabularies, in serialized bytes; the whole
/// answer, this plus `[agent] memory_bytes`, is filled in order (manual, facts, record) and kept
/// small because an answer the harness will not show inline is read by nobody. At the default
/// `memory_bytes` of 16 KiB the answer is at most 40 KiB, so at most 40,960 tokens, since no token
/// is shorter than one byte.
pub const CONTEXT_CAP: usize = 24 * 1024;

/// What the answer leaves unspent so `OPERATOR.md` can grow without a cut: a fifth of the cap,
/// weighed against the real manual by `app/cli/tests/context_headroom.rs`.
pub const CONTEXT_HEADROOM: usize = CONTEXT_CAP / 5;

/// What the list of components and their situations may spend, so the manual's room is a constant.
const GROUPS_BUDGET: usize = 1024;

/// The bytes a value costs as the agent is sent it, pretty-printed (`commands::mcp`): a string
/// costs the same printed either way; an object's layout does not.
pub(crate) fn wire_len<T: serde::Serialize + ?Sized>(value: &T) -> usize {
    serde_json::to_string_pretty(value).map_or(usize::MAX, |wire| wire.len())
}

/// `text` cut at a line boundary to cost at most `budget` bytes, with a last line saying
/// so; empty when even that notice does not fit.
fn within(text: &str, budget: usize, file: &str) -> String {
    if wire_len(text) <= budget {
        return text.to_owned();
    }
    let notice = format!(
        "\n\n(… cut here: {file} no longer fits this verb's {CONTEXT_CAP}-byte answer. \
         The whole file is in the repository, and the agent reads what is above.)"
    );
    if wire_len(&notice) > budget {
        return String::new();
    }
    // The quotes are paid once, by the notice; escaping is per character, so lines add.
    let mut kept = String::new();
    let mut spent = wire_len(&notice);
    for line in text.split_inclusive('\n') {
        let cost = wire_len(line) - 2;
        if spent + cost > budget {
            break;
        }
        spent += cost;
        kept.push_str(line);
    }
    kept + &notice
}

/// The entries that fit `budget` bytes, with a last entry counting the rest.
fn listed(items: &[String], budget: usize) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    let mut spent = 0usize;
    for (at, item) in items.iter().enumerate() {
        // `+ 1` for the comma this entry costs inside the array.
        let cost = wire_len(item) + 1;
        if spent + cost > budget {
            kept.push(format!(
                "(… and {} more, past this verb's budget)",
                items.len() - at
            ));
            return kept;
        }
        spent += cost;
        kept.push(item.clone());
    }
    kept
}

/// `OPERATOR.md` and the authoring vocabularies, under [`CONTEXT_CAP`]: the secretary's
/// `context`. `CLAUDE.md` stays out: it is already the session's memory.
pub fn manual(manuals: &dyn Manuals, deployment: &Deployment, groups: &[String]) -> Value {
    manual_within(manuals, deployment, groups, CONTEXT_CAP)
}

/// The agent's `context`: [`manual`], then the secretary's memory in what is left of
/// `CONTEXT_CAP + memory_bytes`.
pub fn context(
    manuals: &dyn Manuals,
    deployment: &Deployment,
    groups: &[String],
    memory: Result<&Memory, &Refusal>,
    record: Result<&OwnersRecord, &Refusal>,
    memory_bytes: usize,
) -> Value {
    // What the `memory` key costs beside its string, measured as the answer is laid out; the
    // manual leaves the string room to say at least that nothing fits.
    let key = wire_len(&json!({"a": 0, "memory": ""})) - wire_len(&json!({"a": 0})) - 2;
    let least = wire_len(super::remembered::TOO_BIG);
    let mut answer = manual_within(manuals, deployment, groups, CONTEXT_CAP - key - least);
    let room = (CONTEXT_CAP + memory_bytes).saturating_sub(wire_len(&answer) + key);
    answer["memory"] = Value::String(timings::timed(timings::Phase::Remembered, || {
        super::remembered::remembered(memory, record, room)
    }));
    answer
}

fn manual_within(
    manuals: &dyn Manuals,
    deployment: &Deployment,
    groups: &[String],
    cap: usize,
) -> Value {
    let read = |which: Manual| {
        manuals
            .document(which)
            .unwrap_or_else(|| format!("({} is not present)", which.file_name()))
    };
    let groups = listed(groups, GROUPS_BUDGET);
    let upkeep = deployment
        .upkeep
        .as_ref()
        .map_or(Value::Null, |chain| json!(chain.as_str()));
    let shape = |operator: String| {
        json!({
            "constitution": "Not carried here: CLAUDE.md is already your project memory.",
            "operator_manual": operator,
            "authoring": {
                "groups": groups,
                "upkeep_chain": upkeep,
                "rationale": "required: the reason of the todo's moves, and of its cycle where it \
                              has one; with a cycle it becomes the comment above it.",
                "note": "You do not edit files. todo_add and todo_update take \
                         fields. `body`, `detail` and `detail_append` are Typst \
                         MARKUP, checked before anything is stored: write `*bold*`, \
                         `_emph_`, lists, `#link(\"https://...\")[text]`, and \
                         backslash a character you mean literally (`\\$`, `\\@`, \
                         `\\#`, `\\*`). A refusal names the line and column. Every \
                         other field is plain text, escaped for you.",
            },
        })
    };
    let fixed = wire_len(&shape(String::new()));
    let room = cap.saturating_sub(fixed);
    shape(within(&read(Manual::Operator), room, "OPERATOR.md"))
}

pub(crate) fn todo_show(
    caps: &Agent<'_>,
    chain: &ChainPolicy,
    todo_id: &str,
) -> Result<Value, Refusal> {
    let sides = caps.chain.sides()?;
    let nodes = &sides.0;
    let now = caps.clock.now();
    let Some(found) = todos::current(nodes, now, todo_id) else {
        return Ok(json!({
            "ok": false,
            "error": Refusal::no_todo(todo_id).message(),
        }));
    };
    let block = todos::render_current(&sides, now, &chain.untrusted, &found)?;
    let held = Held::read(&sides, todo_id, now, &chain.untrusted)?;
    Ok(json!({
        "ok": true,
        "todo_id": todo_id,
        "block": block,
        "fields": {
            "kind": found.payload.kind.as_str(),
            "created": format!(
                "{:04}-{:02}-{:02}",
                found.payload.created.year(),
                found.payload.created.month(),
                found.payload.created.day()
            ),
            "body": found.payload.body.as_str(),
            "detail": Some(found.payload.detail.as_str()).filter(|d| !d.is_empty()),
            "waiting_on": Some(found.payload.waiting_on.as_str()).filter(|w| !w.is_empty()),
            "spec": held.specs().first().map_or(Value::Null, to_json),
            "rationale": found.payload.rationale,
            "source": found.payload.source.as_ref().map_or(Value::Null, |s| json!({
                "sender": s.sender.as_str(),
                "subject": s.subject.as_str(),
                "date": fpl::iso(fpl::instant_of(s.date)),
                "hash": s.hash.as_str(),
                "thread_id": s.thread_id.as_str(),
                "message_id": s.message_id.as_str(),
            })),
        },
        "authored": {
            "at": fpl::iso(fpl::instant_of(found.header.at)),
            "actor": found.header.actor.as_str(),
        },
        "context": suzatary_record::context::of(&sides, &chain.untrusted, &found.header.todo, now),
    }))
}

pub(crate) fn history(chain: &dyn Reads<ChainEvent>, todo: &str) -> Result<Value, Refusal> {
    let events = events_of(chain)?;
    let lines: Vec<String> = events
        .iter()
        .filter(|e| e.header.todo.as_str() == todo)
        .map(|e| {
            let note = note_of(e);
            format!(
                "{}  {}  {}{}",
                e.kind_name().to_lowercase(),
                fpl::iso(fpl::instant_of(e.header.at)),
                e.header.actor.as_str(),
                if note.is_empty() {
                    String::new()
                } else {
                    format!("  — {note}")
                }
            )
        })
        .collect();
    Ok(Value::String(if lines.is_empty() {
        format!("(no events for todo {})", shown(todo))
    } else {
        lines.join("\n")
    }))
}

fn note_of(event: &TodoEvent) -> &str {
    match &event.kind {
        EventKind::Created { note, .. }
        | EventKind::Completed { note }
        | EventKind::Cancelled { note }
        | EventKind::Reopened { note }
        | EventKind::Tended { note }
        | EventKind::SpecRevised { note, .. } => note,
        EventKind::CostRevised(revised) => &revised.note,
        EventKind::GoalRead(read) => &read.note,
        EventKind::EntryRevised(revised) => &revised.note,
        EventKind::Authored(record) => &record.note,
    }
}

pub(crate) fn evaluate(
    caps: &Agent<'_>,
    chain: &ChainPolicy,
    spec: Option<&Value>,
    at_iso: Option<&str>,
) -> Result<Value, Refusal> {
    let Some(spec) = spec else {
        return Ok(json!({"error": "could not parse spec or timestamp: spec_json is required"}));
    };
    let term = match suzatary_base::term_json::from_json(spec) {
        Ok(term) => term,
        Err(failed) => {
            return Ok(json!({
                "error": format!("could not parse spec or timestamp: {failed}"),
            }));
        }
    };
    let at = match at_iso {
        None => caps.clock.now(),
        Some(text) => match fpl::parse_iso(text).and_then(|t| {
            fpl::datetime_of(t).map_err(|e| prodrome_data::instant::FplError(e.to_string()))
        }) {
            Ok(at) => at,
            Err(failed) => {
                return Ok(json!({
                    "error": format!("could not parse spec or timestamp: {failed}"),
                }));
            }
        },
    };
    let believed = Believed::of(&*caps.chain.sides()?, at, &chain.untrusted)
        .map_err(|e| Refusal::internal(format!("the chain's specs could not be folded: {e}")))?;
    let env = &believed.env;
    let now = fpl::instant_of(at);
    let linked = fpl::link_term(&term, &Believed::HOME, &believed.stores());
    let term = match linked.at(now) {
        fpl::Standing::Term(closed) => closed,
        fpl::Standing::OnLoop => {
            return Ok(json!({"at": fpl::iso(now), "value": Fulfillment::of_value(None)}));
        }
        fpl::Standing::Unknown(nodes) => {
            let why = suzatary_signatures::believed::unlinked(nodes, &None);
            return Ok(json!({"error": format!("the spec does not link: {why}")}));
        }
    };
    Ok(json!({
        "at": fpl::iso(now),
        "value": Fulfillment::of_value(fpl::fulfillment(term, now, env)),
        "explain": suzatary_base::term_json::explain(term, now, env),
    }))
}

pub(crate) fn verify_chain(chain: &dyn Reads<ChainEvent>) -> String {
    let problems = chain.verify();
    if problems.is_empty() {
        "healthy".to_owned()
    } else {
        problems.join("\n")
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    struct Library {
        operator: String,
    }

    impl Manuals for Library {
        fn document(&self, which: Manual) -> Option<String> {
            Some(match which {
                Manual::Constitution => "the constitution".to_owned(),
                Manual::Operator => self.operator.clone(),
                Manual::Secretary => "the secretary's brief".to_owned(),
            })
        }
    }

    fn groups(count: usize) -> Vec<String> {
        (0..count)
            .map(|n| format!("group{n:04}: A group"))
            .collect()
    }

    /// `context` over an empty memory and a record that did not read, spending nothing beyond
    /// the manual's cap.
    fn bare(manuals: &dyn Manuals, groups: &[String]) -> Value {
        let memory = Memory {
            facts: Vec::new(),
            forgotten: Vec::new(),
            merged: Vec::new(),
            version: 0,
        };
        let unread = Refusal::not_found("no record here".to_owned());
        context(
            manuals,
            &suzatary_testkit::world::deployment::life(),
            groups,
            Ok(&memory),
            Err(&unread),
            0,
        )
    }

    fn paragraphs(lines: usize) -> String {
        use std::fmt::Write as _;

        (0..lines).fold(String::new(), |mut out, n| {
            let _ = writeln!(out, "Line {n} of a document that keeps going, and going.");
            out
        })
    }

    #[test]
    fn the_answer_fits_the_cap_and_an_ordinary_repository_is_carried_whole() {
        let library = Library {
            operator: paragraphs(20_000),
        };
        let answer = bare(&library, &groups(1_000));
        let size = wire_len(&answer);
        assert!(size <= CONTEXT_CAP, "{size} bytes is over the cap");

        let text = serde_json::to_string(&answer).expect("the answer serialises");
        assert!(text.contains("cut here: OPERATOR.md"), "{size}");
        assert!(text.contains("more, past this verb's budget"), "{size}");

        let operator = answer["operator_manual"].as_str().expect("a document");
        assert!(
            operator.starts_with("Line 0 of a document"),
            "{operator:.120}"
        );
        let head = operator.split("\n\n(… cut here").next().expect("a head");
        assert!(head.ends_with("going, and going.\n"), "{head:.120}");

        let library = Library {
            operator: paragraphs(120),
        };
        let answer = bare(&library, &groups(8));
        assert!(wire_len(&answer) <= CONTEXT_CAP);
        assert_eq!(answer["operator_manual"], json!(library.operator));
        assert_eq!(
            answer["authoring"]["groups"][0],
            json!("group0000: A group")
        );
        let constitution = answer["constitution"].as_str().expect("a sentence");
        assert!(constitution.contains("CLAUDE.md"), "{constitution}");
        assert!(constitution.contains("project memory"), "{constitution}");
    }
}
