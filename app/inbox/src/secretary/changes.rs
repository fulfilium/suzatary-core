//! A changeset: chain acts that wait for the owner's tap, whoever proposed them, and the acts a
//! trusted writer performs at once.
//!
//! Acts are stored and events are not, because an `Authored` built at proposal time would undo
//! whatever moved on the chain since; a direct write and a tap build each act the same way.

use crate::secretary::addition::{Addition, Provenance};
use crate::secretary::revision::Revision;
use prodrome_data::event::TodoId;
use prodrome_data::literal::ProdromeError;
use prodrome_todo::group::{Edge, Referent};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::priced::Priced;
use crate::secretary::saying::{Remark, Said};
use crate::situations::{self, no_level};
use prodrome_data::literal::codec::Literal;
use suzatary_base::capability::{Datetime, Typeset};
use suzatary_base::refusal::{Refusal, shown as quoted};
use suzatary_base::writer::Writer;
use suzatary_base::zone::Moment;
use suzatary_record::entries;
use suzatary_record::level::Level;
use suzatary_record::moves::{Moving, text};
use suzatary_record::record::{ChainEvent, EventKind, Node, Sides, TodoEvent, is_absent};
use suzatary_record::todo::{Patch, Price, TodoFields, TodoPatch};
use suzatary_signatures::believed::{Believed, Preview};
use suzatary_todo::authoring::{self, NewTodo};
use suzatary_todo::held::Held;
use suzatary_todo::members;
use suzatary_todo::waits::Waits;
use suzatary_todo::work::{self, Cancel};

/// One chain act; no `Undo`, since the last event may be the owner's. It serialises as the JSON a
/// model is shown, and never reads from it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Literal)]
#[serde(tag = "act", rename_all = "lowercase")]
#[literal(crate = prodrome_data)]
pub enum Act {
    Add(Addition),
    Update(Revision),
    Complete {
        todo: String,
        /// What happened, in a sentence. "" for none.
        note: String,
    },
    Cancel {
        todo: String,
        /// Why, in a sentence. "" for none.
        note: String,
    },
    /// Close a todo that nobody needs any more, so the goals it holds down rise as if it were done.
    /// After a `Cancel` they keep their levels.
    Moot {
        todo: String,
        /// Why, in a sentence. "" for none.
        note: String,
    },
    Reopen {
        todo: String,
        /// Why, in a sentence. "" for none.
        note: String,
    },
    /// A pass at a recurring todo: done again, and still open.
    Tend {
        todo: String,
        /// What happened, in a sentence. "" for none.
        note: String,
    },
    /// Set a situation's level, with a fresh reason for it.
    Reprice {
        todo: String,
        /// A whole percentage.
        #[literal(rename = "priority", with = flat_price)]
        level: u32,
        rationale: String,
    },
    /// Declare a situation at a level, and name it as a member of its component, in one act.
    Situation {
        #[serde(rename = "todo")]
        situation: String,
        /// Typst markup, as the body of a todo is.
        title: String,
        component: String,
        /// A whole percentage from 0 to 100, as a price is: low is urgent.
        level: u32,
        why: String,
    },
    /// Revise what doing a todo moves: edits to its moves and its deadline, in the text of
    /// `suzatary_record::moves::text`.
    Moves {
        todo: String,
        /// `+s=0.7,+t=0.7/0.4,-u`; "" for no edit, as when only the deadline changes.
        moves: String,
        /// A day, or `none`; kept when absent.
        due: Patch<String>,
        why: String,
    },
    /// Attach todos to a group and detach others from it, the group's price kept.
    Members {
        #[serde(rename = "todo")]
        group: String,
        add: Vec<String>,
        remove: Vec<String>,
    },
    /// Record a note, a decision or a rule on a todo, which reaches the todos below it, or revise
    /// or retire one of its entries.
    Note(Remark),
}

#[derive(Deserialize, JsonSchema)]
struct Named {
    todo: String,
    act: String,
}

#[derive(Deserialize, JsonSchema)]
struct Adding {
    body: String,
    rationale: String,
    #[serde(default = "suzatary_record::todo::fields::plain_kind")]
    kind: String,
    #[serde(default)]
    detail: String,
    #[serde(default)]
    waiting_on: String,
    parent: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
struct Updating {
    body: Option<String>,
    detail: Option<String>,
    detail_append: Option<String>,
    rationale: Option<String>,
    waiting_on: Option<String>,
    #[serde(default)]
    clear_waiting_on: bool,
}

#[derive(Deserialize, JsonSchema)]
struct Noted {
    #[serde(default)]
    note: String,
}

#[derive(Deserialize, JsonSchema)]
struct Repricing {
    level: String,
    rationale: String,
}

#[derive(Deserialize, JsonSchema)]
struct Declaring {
    title: String,
    component: String,
    level: String,
    why: String,
}

#[derive(Deserialize, JsonSchema)]
struct Revising {
    #[serde(default)]
    moves: String,
    due: Option<String>,
    why: String,
}

#[derive(Deserialize, JsonSchema)]
struct Regrouping {
    #[serde(default)]
    add: Vec<String>,
    #[serde(default)]
    remove: Vec<String>,
}

/// An `add` as a model spelled it, its price already read.
fn added_of(
    todo: String,
    priority: Option<Price>,
    fields: &Map<String, Value>,
) -> Result<Act, Refusal> {
    let Adding {
        body,
        rationale,
        kind,
        detail,
        waiting_on,
        parent,
    } = crate::verb::parse(fields)?;
    Ok(Act::Add(Addition {
        todo,
        fields: TodoFields {
            body,
            rationale,
            kind,
            category: String::new(),
            price: priority,
            detail,
            waiting_on,
        },
        from: Provenance {
            parent,
            ..Provenance::default()
        },
    }))
}

/// An `update` as a model spelled it, its price already read.
fn updated_of(
    todo: String,
    priority: Option<Price>,
    fields: &Map<String, Value>,
) -> Result<Act, Refusal> {
    let Updating {
        body,
        detail,
        detail_append,
        rationale,
        waiting_on,
        clear_waiting_on,
    } = crate::verb::parse(fields)?;
    Ok(Act::Update(Revision {
        todo,
        fields: TodoPatch {
            body: body.into(),
            detail: detail.into(),
            detail_append: detail_append.into(),
            rationale: rationale.into(),
            price: priority.into(),
            waiting_on: waiting_on.into(),
            clear_waiting_on,
            ..TodoPatch::default()
        },
    }))
}

impl Act {
    #[must_use]
    pub fn todo(&self) -> &str {
        match self {
            Act::Add(Addition { todo, .. })
            | Act::Update(Revision { todo, .. })
            | Act::Complete { todo, .. }
            | Act::Cancel { todo, .. }
            | Act::Moot { todo, .. }
            | Act::Reopen { todo, .. }
            | Act::Tend { todo, .. }
            | Act::Reprice { todo, .. }
            | Act::Situation {
                situation: todo, ..
            }
            | Act::Moves { todo, .. }
            | Act::Members { group: todo, .. }
            | Act::Note(Remark { todo, .. }) => todo,
        }
    }

    /// The word a refusal and a record line name it by.
    #[must_use]
    pub fn word(&self) -> &'static str {
        match self {
            Act::Add(_) => "add",
            Act::Update(_) => "update",
            Act::Complete { .. } => "complete",
            Act::Cancel { .. } => "cancel",
            Act::Moot { .. } => "moot",
            Act::Reopen { .. } => "reopen",
            Act::Tend { .. } => "tend",
            Act::Reprice { .. } => "reprice",
            Act::Situation { .. } => "situation",
            Act::Moves { .. } => "moves",
            Act::Members { .. } => "members",
            Act::Note(_) => "note",
        }
    }

    /// Reads one out of the JSON a model wrote: which act and on which todo, its price in any
    /// spelling, then only the fields that act takes.
    pub fn of(fields: &Map<String, Value>) -> Result<Self, Refusal> {
        let Named { todo, act } = crate::verb::parse(fields)?;
        let priority = crate::verb::parse::<Priced>(fields)?.price()?;
        match act.as_str() {
            "add" => added_of(todo, priority, fields),
            "update" => updated_of(todo, priority, fields),
            "complete" => Ok(Act::Complete {
                todo,
                note: crate::verb::parse::<Noted>(fields)?.note,
            }),
            "cancel" => Ok(Act::Cancel {
                todo,
                note: crate::verb::parse::<Noted>(fields)?.note,
            }),
            "moot" => Ok(Act::Moot {
                todo,
                note: crate::verb::parse::<Noted>(fields)?.note,
            }),
            "reopen" => Ok(Act::Reopen {
                todo,
                note: crate::verb::parse::<Noted>(fields)?.note,
            }),
            "tend" => Ok(Act::Tend {
                todo,
                note: crate::verb::parse::<Noted>(fields)?.note,
            }),
            "reprice" => {
                let Repricing { level, rationale } = crate::verb::parse(fields)?;
                Ok(Act::Reprice {
                    todo,
                    level: crate::priced::percent(&level, "level")?,
                    rationale,
                })
            }
            "situation" => {
                let Declaring {
                    title,
                    component,
                    level,
                    why,
                } = crate::verb::parse(fields)?;
                Ok(Act::Situation {
                    situation: todo,
                    title,
                    component,
                    level: crate::priced::percent(&level, "level")?,
                    why,
                })
            }
            "moves" => {
                let Revising { moves, due, why } = crate::verb::parse(fields)?;
                Ok(Act::Moves {
                    todo,
                    moves,
                    due: due.into(),
                    why,
                })
            }
            "members" => {
                let Regrouping { add, remove } = crate::verb::parse(fields)?;
                Ok(Act::Members {
                    group: todo,
                    add,
                    remove,
                })
            }
            "note" => Ok(Act::Note(Remark {
                todo,
                saying: crate::verb::parse::<Said>(fields)?.saying()?,
            })),
            other => Err(Refusal::bad_request(format!(
                "no act named {} — an act is one of add, update, complete, cancel, moot, reopen, \
                 tend, reprice, situation, moves, members, note",
                quoted(other)
            ))),
        }
    }

    /// The events this act is against `sides`, the chain plus the changeset's earlier acts; an
    /// add under a parent is two, the child and the parent's revision.
    pub fn events(
        &self,
        chain: &str,
        sides: &Sides,
        building: &Building<'_>,
    ) -> Result<Vec<TodoEvent>, Refusal> {
        let Building {
            now,
            by,
            untrusted,
            typeset,
        } = *building;
        let nodes = &sides.0[..];
        let at = now.at;
        match self {
            Act::Add(Addition { todo, fields, from }) => {
                added(todo, fields, from, chain, sides, building)
            }
            Act::Update(Revision { todo, fields }) => revised(todo, fields, chain, sides, building),
            Act::Reprice {
                todo,
                level,
                rationale,
            } => {
                if !existing(nodes, at, todo)?.payload.is_situation() {
                    return Err(no_level(todo));
                }
                levelled(todo, *level, rationale, sides, building)
            }
            Act::Situation {
                situation,
                title,
                component,
                level,
                why,
            } => declared(
                &Declared {
                    situation,
                    title,
                    component,
                    level: *level,
                    why,
                },
                chain,
                sides,
                building,
            ),
            Act::Moves {
                todo,
                moves,
                due,
                why,
            } => {
                let moving = moving(todo, moves, due, why)?;
                work::revise_moves(sides, &moving, now, by.actor(), untrusted)
            }
            Act::Members { group, add, remove } => work::stated(
                sides,
                regrouped(group, add, remove, sides, building)?,
                untrusted,
            ),
            Act::Note(Remark { todo, saying }) => entries::revision(
                sides,
                untrusted,
                todo,
                &saying.noting(todo, typeset)?,
                at,
                by.actor(),
            )
            .map(|revised| vec![revised]),
            Act::Complete { todo, note } => lifecycle(nodes, todo, note, |t, n| {
                prodrome_todo::event::mk_completed(t, at, by.actor(), n)
            }),
            Act::Cancel { todo, note } => {
                work::cancel(sides, todo, Cancel::Nobody, at, by.actor(), untrusted, note)
            }
            Act::Moot { todo, note } => work::cancel(
                sides,
                todo,
                Cancel::NoFault,
                at,
                by.actor(),
                untrusted,
                note,
            ),
            Act::Reopen { todo, note } => lifecycle(nodes, todo, note, |t, n| {
                prodrome_todo::event::mk_reopened(t, at, by.actor(), n)
            }),
            Act::Tend { todo, note } => lifecycle(nodes, todo, note, |t, n| {
                prodrome_todo::event::mk_tended(t, at, by.actor(), n)
            }),
        }
    }
}

/// Each of `ids` as a member with the default weight and no offset.
fn attaching(ids: &[String]) -> Result<Vec<Edge>, Refusal> {
    ids.iter()
        .map(|id| {
            TodoId::new(id)
                .map(Edge::to)
                .map_err(|failed| Refusal::bad_request(failed.to_string()))
        })
        .collect()
}

/// Each of `ids` as a member to detach.
fn detaching(ids: &[String]) -> Result<Vec<Referent>, Refusal> {
    ids.iter()
        .map(|id| {
            TodoId::new(id)
                .map(Referent::Here)
                .map_err(|failed| Refusal::bad_request(failed.to_string()))
        })
        .collect()
}

/// `group` with `add` attached and `remove` detached, its own price kept.
fn regrouped(
    group: &str,
    add: &[String],
    remove: &[String],
    sides: &Sides,
    building: &Building<'_>,
) -> Result<TodoEvent, Refusal> {
    let at = building.now.at;
    let believed = Believed::of(sides, at, building.untrusted)
        .map_err(|failed| Refusal::internal(failed.to_string()))?;
    members::recompose(
        &Held::of(&believed, group)?,
        &attaching(add)?,
        &detaching(remove)?,
        &Patch::Keep,
        &believed.stores(),
        at,
        building.by.actor(),
    )
}

fn moving(todo: &str, moves: &str, due: &Patch<String>, why: &str) -> Result<Moving, Refusal> {
    Ok(Moving {
        todo: todo.to_owned(),
        edits: text::edits(moves).map_err(Refusal::bad_request)?,
        due: match due {
            Patch::Keep => Patch::Keep,
            Patch::Set(day) => Patch::Set(text::due(day).map_err(Refusal::bad_request)?),
        },
        why: why.to_owned(),
    })
}

/// `todo` with `patch` applied, judged against the waits of `sides`.
fn revised(
    todo: &str,
    patch: &TodoPatch,
    chain: &str,
    sides: &Sides,
    building: &Building<'_>,
) -> Result<Vec<TodoEvent>, Refusal> {
    let waits = Waits::of(chain, sides, building.now.at, building.untrusted)?;
    let event = authoring::update_todo(
        &Held::read(sides, todo, building.now.at, building.untrusted)?,
        patch,
        building.now,
        building.by.actor(),
        &waits,
        "",
        building.typeset,
    )?;
    work::stated(sides, event, building.untrusted)
}

/// A new todo, and its parent's revision when it names one.
fn added(
    todo: &str,
    fields: &TodoFields,
    from: &Provenance,
    chain: &str,
    sides: &Sides,
    building: &Building<'_>,
) -> Result<Vec<TodoEvent>, Refusal> {
    let Building {
        now,
        by,
        untrusted,
        typeset,
    } = *building;
    let nodes = &sides.0;
    let at = now.at;
    if suzatary_todo::todos::current(nodes, at, todo).is_some() {
        return Err(Refusal::conflict(format!(
            "todo {} already exists — update it instead of adding it again",
            quoted(todo)
        )));
    }
    let waits = Waits::of(chain, sides, at, untrusted)?;
    let new = NewTodo {
        todo: todo.to_owned(),
        fields: fields.clone(),
        source: from.source.clone(),
        subtodos: Vec::new(),
    };
    let dated = |mut event: TodoEvent| {
        if let (Some(day), EventKind::Authored(child)) = (from.created, &mut event.kind) {
            child.created = day;
        }
        event
    };
    match &from.parent {
        None => authoring::build_todo(&new, now, by.actor(), &waits, typeset)
            .map(|event| vec![dated(event)]),
        Some(parent) => {
            let believed = Believed::of(sides, at, untrusted)
                .map_err(|failed| Refusal::internal(failed.to_string()))?;
            let (child, revision) = authoring::build_subtodo(
                &new,
                &Held::of(&believed, parent)?,
                &believed.stores(),
                now,
                by.actor(),
                &waits,
                typeset,
            )?;
            work::stated_after(sides, dated(child), revision, untrusted)
        }
    }
}

/// A situation a card declares, as the act holds it.
struct Declared<'a> {
    situation: &'a str,
    title: &'a str,
    component: &'a str,
    level: u32,
    why: &'a str,
}

/// A level from a card's whole percentage.
fn level_of(percent: u32) -> Result<Level, Refusal> {
    Level::new(f64::from(percent) / 100.0)
}

/// The situation as a new record at its level, and its component with the situation attached.
fn declared(
    declared: &Declared<'_>,
    chain: &str,
    sides: &Sides,
    building: &Building<'_>,
) -> Result<Vec<TodoEvent>, Refusal> {
    let Declared {
        situation,
        title,
        component,
        level,
        why,
    } = declared;
    let nodes = &sides.0;
    let at = building.now.at;
    if suzatary_todo::todos::current(nodes, at, situation).is_some() {
        return Err(Refusal::conflict(format!(
            "todo {} already exists — set its level instead of declaring it again",
            quoted(situation)
        )));
    }
    let waits = Waits::of(chain, sides, at, building.untrusted)?;
    let new = NewTodo {
        todo: (*situation).to_owned(),
        fields: situations::fields(title, why),
        source: None,
        subtodos: Vec::new(),
    };
    let record = situations::build(
        &new,
        &level_of(*level)?,
        building.now,
        building.by.actor(),
        &waits,
        building.typeset,
    )?;
    let member = regrouped(component, &[(*situation).to_owned()], &[], sides, building)?;
    work::stated_after(sides, record, member, building.untrusted)
}

/// The situation `todo` at the level `reprice` names, for the reason `why`.
fn levelled(
    todo: &str,
    level: u32,
    why: &str,
    sides: &Sides,
    building: &Building<'_>,
) -> Result<Vec<TodoEvent>, Refusal> {
    let at = building.now.at;
    let before = Held::read(sides, todo, at, building.untrusted)?.stretch(at);
    let event = situations::set_level(&before, &level_of(level)?, why, at, building.by.actor())?;
    work::stated(sides, event, building.untrusted)
}

#[derive(Clone, Copy)]
pub struct Building<'a> {
    /// The instant, and the zone a day is read in.
    pub now: Moment,
    pub by: Writer,
    /// The chain's untrusted actors, which a subtodo's loop check folds under.
    pub untrusted: &'a prodrome_data::policy::Untrusted,
    /// Typst, which admits every body.
    pub typeset: &'a dyn Typeset,
}

fn existing(
    nodes: &[Node],
    at: Datetime,
    todo: &str,
) -> Result<suzatary_record::record::Authored, Refusal> {
    suzatary_todo::todos::current(nodes, at, todo).ok_or_else(|| Refusal::no_todo(todo))
}

/// The typo guard `record` has: some event on the chain must already mention the todo.
fn known(nodes: &[Node], todo: &str) -> Result<(), Refusal> {
    if nodes
        .iter()
        .filter_map(|node| node.event())
        .any(|event| event.header.todo.as_str() == todo)
    {
        Ok(())
    } else {
        Err(Refusal::no_todo(todo))
    }
}

fn lifecycle(
    nodes: &[Node],
    todo: &str,
    note: &str,
    build: impl FnOnce(&str, &str) -> Result<TodoEvent, prodrome_data::literal::ProdromeError>,
) -> Result<Vec<TodoEvent>, Refusal> {
    known(nodes, todo)?;
    build(todo, note)
        .map(|event| vec![event])
        .map_err(|failed| Refusal::bad_request(failed.to_string()))
}

/// The acts in order, never empty.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(crate = prodrome_data, rename = "Changes", new = Changeset::stored)]
pub struct Changeset {
    chain: String,
    acts: Vec<Act>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "a changeset names at least one act — add, update, complete, cancel, moot, reopen, tend, \
     reprice, situation, moves, members or note"
)]
pub struct NoActs;

impl Changeset {
    pub fn new(chain: impl Into<String>, acts: Vec<Act>) -> Result<Self, NoActs> {
        if acts.is_empty() {
            return Err(NoActs);
        }
        Ok(Self {
            chain: chain.into(),
            acts,
        })
    }

    fn stored(chain: String, acts: Vec<Act>) -> Result<Self, ProdromeError> {
        Self::new(chain, acts).map_err(|failed| ProdromeError::invalid(failed.to_string()))
    }

    /// The one chain these acts are against, named when proposed.
    #[must_use]
    pub fn chain(&self) -> &str {
        &self.chain
    }

    #[must_use]
    pub fn acts(&self) -> &[Act] {
        &self.acts
    }
}

/// Every act as its events, the one build pass the diff, the proposal check and the tap share.
pub fn events_of(
    changeset: &Changeset,
    chain: &Preview,
    building: &Building<'_>,
) -> Result<Vec<TodoEvent>, Refusal> {
    build(changeset, chain, building)
        .map_err(|(index, failed)| named(index, &changeset.acts()[index], &failed))
}

/// [`events_of`], a refusal with the index of the act that gave it.
fn build(
    changeset: &Changeset,
    chain: &Preview,
    building: &Building<'_>,
) -> Result<Vec<TodoEvent>, (usize, Refusal)> {
    let mut preview = chain.clone();
    let mut built = Vec::with_capacity(changeset.acts().len());
    for (index, act) in changeset.acts().iter().enumerate() {
        let events = act
            .events(changeset.chain(), preview.sides(), building)
            .map_err(|failed| (index, failed))?;
        ahead(&mut preview, &events).map_err(|failed| (index, failed))?;
        built.extend(events);
    }
    Ok(built)
}

fn ahead(preview: &mut Preview, events: &[TodoEvent]) -> Result<(), Refusal> {
    for event in events {
        preview
            .ahead(event.clone())
            .map_err(|failed| Refusal::internal(failed.to_string()))?;
    }
    Ok(())
}

/// The places of the `acts` that change nothing when they are done in order on `chain`: after such
/// an act its todo reads the same, the reason the act states aside.
pub fn idle(
    name: &str,
    acts: &[Act],
    chain: &Preview,
    building: &Building<'_>,
) -> Result<Vec<usize>, Refusal> {
    let mut preview = chain.clone();
    let mut idle = Vec::new();
    for (index, act) in acts.iter().enumerate() {
        match changed_by(name, act, &preview, building)
            .map_err(|failed| named(index, act, &failed))?
        {
            None => idle.push(index),
            Some(events) => ahead(&mut preview, &events)?,
        }
    }
    Ok(idle)
}

/// The events of `act`, or `None` where they leave its todo as it is.
fn changed_by(
    name: &str,
    act: &Act,
    preview: &Preview,
    building: &Building<'_>,
) -> Result<Option<Vec<TodoEvent>>, Refusal> {
    let sides = preview.sides();
    match act {
        Act::Update(_) => {
            let events = act.events(name, sides, building)?;
            let believed = Believed::of(sides, building.now.at, building.untrusted)
                .map_err(|failed| Refusal::internal(failed.to_string()))?;
            let same = events.iter().all(|event| rewrites(event, &believed));
            Ok((!same).then_some(events))
        }
        Act::Moves {
            todo,
            moves,
            due,
            why,
        } => {
            let events = work::moved(
                sides,
                &moving(todo, moves, due, why)?,
                building.now,
                building.by.actor(),
                building.untrusted,
            )?;
            Ok((!events.is_empty()).then_some(events))
        }
        Act::Add(_)
        | Act::Complete { .. }
        | Act::Cancel { .. }
        | Act::Moot { .. }
        | Act::Reopen { .. }
        | Act::Tend { .. }
        | Act::Reprice { .. }
        | Act::Situation { .. }
        | Act::Members { .. }
        | Act::Note(_) => act.events(name, sides, building).map(Some),
    }
}

/// Whether `event` writes what its todo reads already, its rationale aside. A write settles a
/// conflict, so it says something new of a todo with two candidates; a spec `Absent` leaves the
/// spec in force alone.
fn rewrites(event: &TodoEvent, believed: &Believed) -> bool {
    let EventKind::Authored(after) = &event.kind else {
        return false;
    };
    let id = &event.header.todo;
    let Some([before]) = believed.content.get(id).map(Vec::as_slice) else {
        return false;
    };
    let spec = &after.spec;
    let priced = is_absent(spec)
        || believed
            .specs
            .get(id)
            .is_some_and(|held| held[..] == [spec.clone()]);
    let mut content = (**after).clone();
    content.spec.clone_from(&before.payload.spec);
    content.rationale.clone_from(&before.payload.rationale);
    priced && content == before.payload
}

fn named(index: usize, act: &Act, failed: &Refusal) -> Refusal {
    Refusal::new(
        failed.status(),
        format!(
            "Nothing changed. Step {}, {} {}, could not be done: {}",
            index + 1,
            act.word(),
            act.todo(),
            failed.message()
        ),
    )
}

/// Why a changeset did not land, by whether anything did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unapplied {
    /// Refused before the first append: nothing is on the chain.
    Refused(Refusal),
    /// An append failed: the events before it are on the chain, and the one that failed may be.
    Appending(Refusal),
}

/// Whether `changeset` would build against `chain` as it stands, nothing appended, so a
/// changeset the chain would refuse is refused while it is fixable, whoever proposed it.
pub fn checked(
    changeset: &Changeset,
    chain: &dyn suzatary_store::store::Reads<ChainEvent>,
    building: &Building<'_>,
) -> Result<(), Refusal> {
    let preview =
        Preview::of(chain.objects()?).map_err(|failed| Refusal::internal(failed.to_string()))?;
    events_of(changeset, &preview, building).map(|_| ())
}

/// A changeset as the Inbox draws it against the chain now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown {
    /// Every act builds: the rows of its diff.
    Rows(Vec<crate::wire::inbox::ProposedObject>),
    /// An act no longer builds, in the box's words.
    Refused(String),
}

impl Shown {
    /// The rows and the refusal's words (`""` while there is none), as a model reads a card.
    #[must_use]
    pub fn into_parts(self) -> (Vec<crate::wire::inbox::ProposedObject>, String) {
        match self {
            Self::Rows(rows) => (rows, String::new()),
            Self::Refused(why) => (Vec::new(), why),
        }
    }
}

/// The changeset drawn as rows of a diff, or as the refusal of an act that
/// no longer builds.
#[must_use]
pub fn shown(changeset: &Changeset, chain: &Preview, building: &Building<'_>) -> Shown {
    match build(changeset, chain, building) {
        Ok(built) => match crate::secretary::diff::shown(
            chain,
            &built,
            building.untrusted,
            building.now.zone,
        ) {
            Ok(rows) => Shown::Rows(rows),
            Err(error) => Shown::Refused(error.to_string()),
        },
        Err((index, failed)) => Shown::Refused(
            named(index, &changeset.acts()[index], &failed)
                .message()
                .to_owned(),
        ),
    }
}

/// The `acts` argument: an array of records, since a flat string would be a second grammar.
pub fn acts_of(acts: Option<&Value>) -> Result<Vec<Act>, Refusal> {
    let name = "acts";
    let Some(Value::Array(listed)) = acts else {
        return Err(Refusal::bad_request(format!(
            "{name} must be an array of acts, each one an object with an `act` of add, update, \
             complete, cancel, moot, reopen, tend, reprice, situation, moves, members or note"
        )));
    };
    listed
        .iter()
        .enumerate()
        .map(|(index, one)| {
            let Value::Object(fields) = one else {
                return Err(Refusal::bad_request(format!(
                    "{name}[{index}] must be an object with an `act` field"
                )));
            };
            Act::of(fields).map_err(|failed| {
                Refusal::new(
                    failed.status(),
                    format!("act {}: {}", index + 1, failed.message()),
                )
            })
        })
        .collect()
}

/// A reprice's level, stored as the price it was before a situation held a level.
mod flat_price {
    use std::fmt::Display;

    use prodrome_data::literal::codec::{Fields, Literal, record};
    use prodrome_data::literal::{ProdromeError, Value};
    use suzatary_record::todo::price::FLAT_PRICE;

    pub(super) fn to_value(level: &impl Literal) -> Value {
        record(FLAT_PRICE, vec![level.to_value()])
    }

    pub(super) fn from_field(value: Value, _: &dyn Display) -> Result<u32, ProdromeError> {
        Fields::of(value, FLAT_PRICE)?.get("percent")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use suzatary_base::capability::Parses;

    fn args(text: &str) -> Map<String, Value> {
        serde_json::from_str(text).expect("an object")
    }

    #[test]
    fn a_changeset_with_no_acts_is_refused() {
        assert_eq!(Changeset::new("life", Vec::new()).unwrap_err(), NoActs);
        let one = Changeset::new(
            "life",
            vec![Act::Complete {
                todo: "x".to_owned(),
                note: String::new(),
            }],
        )
        .expect("one act");
        assert_eq!(one.chain(), "life");
        assert_eq!(one.acts().len(), 1);
    }

    #[test]
    fn a_proposed_add_names_its_parent() {
        let listed = acts_of(
            args(
                r#"{"acts": [{"act": "add", "todo": "receipt", "body": "File the receipt",
                             "rationale": "The audit group needs it.", "priority": "60%",
                             "parent": "audit"}]}"#,
            )
            .get("acts"),
        )
        .expect("one act");
        assert!(
            matches!(&listed[0], Act::Add(Addition { from, .. }) if from.parent.as_deref() == Some("audit")),
            "{listed:?}"
        );
    }

    /// Old cards hold a category and the vocabulary is pinned, so a stored `Add` reads it; no
    /// deployment names one now, and the todo it makes is the todo a card with none makes.
    #[test]
    fn a_stored_add_with_a_category_performs_as_one_with_none() {
        let add = |category: &str| {
            Act::Add(Addition {
                todo: "permitfiling".to_owned(),
                fields: TodoFields {
                    body: "File the permit renewal".to_owned(),
                    rationale: "A real consequence within weeks.".to_owned(),
                    kind: "todo".to_owned(),
                    category: category.to_owned(),
                    price: None,
                    detail: String::new(),
                    waiting_on: String::new(),
                },
                from: Provenance::default(),
            })
        };
        let now = suzatary_base::zone::Moment {
            at: Datetime::new(2026, 9, 26, 12, 0, 0, 0).expect("an instant"),
            zone: suzatary_base::zone::Zone::UTC,
        };
        let untrusted = prodrome_data::policy::Untrusted::none();
        let building = Building {
            now,
            by: Writer::Assistant,
            untrusted: &untrusted,
            typeset: &Parses,
        };
        let built = |category: &str| {
            add(category)
                .events("life", Preview::chain(&[]).sides(), &building)
                .expect("an add builds")
        };
        assert_eq!(built("home"), built(""));
    }
}
