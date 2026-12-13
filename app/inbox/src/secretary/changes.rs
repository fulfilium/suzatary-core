//! A changeset: chain acts that wait for the owner's tap, whoever proposed them, and the acts a
//! trusted writer performs at once.
//!
//! Acts are stored and events are not, because an `Authored` built at proposal time would undo
//! whatever moved on the chain since; a direct write and a tap build each act the same way.

use prodrome_data::event::TodoId;
use prodrome_data::literal::{ProdromeError, Value as LiteralValue};
use prodrome_todo::group::Edge;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::priced::{PRICE_SPELLINGS, Priced};
use crate::secretary::saying::{Said, Saying};
use crate::situations::{self, Ending};
use prodrome_data::literal::codec::{Constructor, Fields, Literal, arm, no_arm, record};
use suzatary_base::capability::{Datetime, Typeset};
use suzatary_base::refusal::{Refusal, shown as quoted};
use suzatary_base::writer::Writer;
use suzatary_base::zone::Moment;
use suzatary_record::decoration::KINDS;
use suzatary_record::entries;
use suzatary_record::level::Level;
use suzatary_record::moves::{Moving, text};
use suzatary_record::record::{ChainEvent, Node, Sides, Source, TodoEvent};
use suzatary_record::role::Role;
use suzatary_record::todo::{Patch, Price, TodoFields, TodoPatch};
use suzatary_signatures::believed::{Believed, Preview};
use suzatary_todo::authoring::{self, NewTodo};
use suzatary_todo::members;
use suzatary_todo::waits::Waits;

/// One chain act; no `Undo`, since the last event may be the owner's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "act", rename_all = "lowercase")]
pub enum Act {
    Add {
        todo: String,
        #[serde(flatten)]
        fields: TodoFields,
        /// Left out of the JSON form, which only a model reads; the stored literal carries it.
        #[serde(skip)]
        from: Provenance,
    },
    Update {
        todo: String,
        /// Only what is named changes.
        #[serde(flatten)]
        fields: TodoPatch,
    },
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
    /// Move the number, with a fresh reason for it. On a situation the number is its level.
    Reprice {
        todo: String,
        priority: Price,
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
        /// `+s=0.9,+t<=0.4/1,-u`; "" for no edit, as when only the deadline changes.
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
    Note {
        todo: String,
        #[serde(flatten)]
        saying: Saying,
    },
}

/// What an added todo carries beyond its fields; every part is optional data, and the default
/// is a todo created today from no message, under no parent.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Provenance {
    pub source: Option<Source>,
    /// The day it is created on, at midnight; `None` is the day it is built.
    pub created: Option<Datetime>,
    /// The todo it is a subtodo of: the parent's price gains a reference to it in the same act.
    pub parent: Option<String>,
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

/// The kind a stored add is performed as. A card written before `KINDS` lost its second kind
/// holds that kind, and every kind it ever held meant `todo`.
fn performed_kind(stored: &str) -> &str {
    if KINDS.contains(&stored) {
        stored
    } else {
        "todo"
    }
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
    Ok(Act::Add {
        todo,
        fields: TodoFields {
            body,
            rationale,
            kind,
            category: String::new(),
            price: priority.ok_or_else(|| Refusal::bad_request(PRICE_SPELLINGS))?,
            detail,
            waiting_on,
        },
        from: Provenance {
            parent,
            ..Provenance::default()
        },
    })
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
    Ok(Act::Update {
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
    })
}

impl Act {
    #[must_use]
    pub fn todo(&self) -> &str {
        match self {
            Act::Add { todo, .. }
            | Act::Update { todo, .. }
            | Act::Complete { todo, .. }
            | Act::Cancel { todo, .. }
            | Act::Reopen { todo, .. }
            | Act::Tend { todo, .. }
            | Act::Reprice { todo, .. }
            | Act::Situation {
                situation: todo, ..
            }
            | Act::Moves { todo, .. }
            | Act::Members { group: todo, .. }
            | Act::Note { todo, .. } => todo,
        }
    }

    /// The word a refusal and a record line name it by.
    #[must_use]
    pub fn word(&self) -> &'static str {
        match self {
            Act::Add { .. } => "add",
            Act::Update { .. } => "update",
            Act::Complete { .. } => "complete",
            Act::Cancel { .. } => "cancel",
            Act::Reopen { .. } => "reopen",
            Act::Tend { .. } => "tend",
            Act::Reprice { .. } => "reprice",
            Act::Situation { .. } => "situation",
            Act::Moves { .. } => "moves",
            Act::Members { .. } => "members",
            Act::Note { .. } => "note",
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
            "reopen" => Ok(Act::Reopen {
                todo,
                note: crate::verb::parse::<Noted>(fields)?.note,
            }),
            "tend" => Ok(Act::Tend {
                todo,
                note: crate::verb::parse::<Noted>(fields)?.note,
            }),
            "reprice" => {
                let priority = priority.ok_or_else(|| {
                    Refusal::bad_request(
                        "a reprice names the new price: `priority` as a percentage, the \
                         `deadline_*` fields, or a cycle (`recur_every_days` or \
                         `periodic_every_days`)",
                    )
                })?;
                Ok(Act::Reprice {
                    todo,
                    priority,
                    rationale: crate::verb::parse::<Repricing>(fields)?.rationale,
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
            "note" => Ok(Act::Note {
                todo,
                saying: crate::verb::parse::<Said>(fields)?.saying()?,
            }),
            other => Err(Refusal::bad_request(format!(
                "no act named {} — an act is one of add, update, complete, cancel, reopen, tend, \
                 reprice, situation, moves, members, note",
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
            Act::Add { todo, fields, from } => added(todo, fields, from, chain, sides, building),
            Act::Update { todo, fields } => {
                revised(&existing(nodes, at, todo)?, fields, chain, sides, building)
            }
            Act::Reprice {
                todo,
                priority,
                rationale,
            } => {
                let before = existing(nodes, at, todo)?;
                if before.payload.role() == Role::Situation {
                    return levelled(&before, priority, rationale, chain, sides, building);
                }
                let patch = TodoPatch {
                    rationale: Patch::Set(rationale.clone()),
                    price: Patch::Set(priority.clone()),
                    ..TodoPatch::default()
                };
                revised(&before, &patch, chain, sides, building)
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
                let moving = Moving {
                    todo: todo.clone(),
                    edits: text::edits(moves).map_err(Refusal::bad_request)?,
                    due: match due {
                        Patch::Keep => Patch::Keep,
                        Patch::Set(day) => {
                            Patch::Set(text::due(day).map_err(Refusal::bad_request)?)
                        }
                    },
                    why: why.clone(),
                };
                authoring::revise_effects(sides, &moving, now, by.actor(), untrusted)
                    .map(|event| vec![event])
            }
            Act::Members { group, add, remove } => {
                regrouped(group, add, remove, sides, building).map(|event| vec![event])
            }
            Act::Note { todo, saying } => entries::revision(
                sides,
                untrusted,
                todo,
                &saying.noting(todo, typeset)?,
                at,
                by.actor(),
            )
            .map(|revised| vec![TodoEvent::EntryRevised(revised)]),
            Act::Complete { todo, note } => {
                ending(chain, sides, todo, Ending::Completed, note, building)
            }
            Act::Cancel { todo, note } => {
                ending(chain, sides, todo, Ending::Cancelled, note, building)
            }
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
        &existing(&sides.0, at, group)?,
        &attaching(add)?,
        remove,
        &Patch::Keep,
        &believed.stores(),
        at,
        building.by.actor(),
    )
}

/// `before` with `patch` applied, judged against the waits of `sides`.
fn revised(
    before: &suzatary_record::record::Authored,
    patch: &TodoPatch,
    chain: &str,
    sides: &Sides,
    building: &Building<'_>,
) -> Result<Vec<TodoEvent>, Refusal> {
    let waits = Waits::of(chain, sides, building.now.at, building.untrusted)?;
    authoring::update_todo(
        before,
        patch,
        building.now,
        building.by.actor(),
        &waits,
        "",
        building.typeset,
    )
    .map(|event| vec![event])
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
        fields: TodoFields {
            kind: performed_kind(&fields.kind).to_owned(),
            ..fields.clone()
        },
        source: from.source.clone(),
        subtodos: Vec::new(),
    };
    let mut built = match &from.parent {
        None => vec![authoring::build_todo(
            &new,
            now,
            by.actor(),
            &waits,
            typeset,
        )?],
        Some(parent) => {
            let parent = existing(nodes, at, parent)?;
            let believed = Believed::of(sides, at, untrusted)
                .map_err(|failed| Refusal::internal(failed.to_string()))?;
            let (child, revision) = authoring::build_subtodo(
                &new,
                &parent,
                &believed.stores(),
                now,
                by.actor(),
                &waits,
                typeset,
            )?;
            vec![child, revision]
        }
    };
    if let (Some(day), Some(TodoEvent::Authored(child))) = (from.created, built.first_mut()) {
        child.payload.created = day;
    }
    Ok(built)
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
        level_of(*level)?,
        building.now,
        building.by.actor(),
        &waits,
        building.typeset,
    )?;
    let member = regrouped(component, &[(*situation).to_owned()], &[], sides, building)?;
    Ok(vec![record, member])
}

/// The situation `before` at the level a flat `price` names, for the reason `why`.
fn levelled(
    before: &suzatary_record::record::Authored,
    price: &Price,
    why: &str,
    chain: &str,
    sides: &Sides,
    building: &Building<'_>,
) -> Result<Vec<TodoEvent>, Refusal> {
    let Price::Flat { percent } = price else {
        return Err(Refusal::bad_request(format!(
            "{} is a situation: its price is a level, a whole percentage like '35%'",
            quoted(before.todo.as_str())
        )));
    };
    situations::set_level(
        before,
        level_of(*percent)?,
        why,
        building.now,
        building.by.actor(),
        &Waits::of(chain, sides, building.now.at, building.untrusted)?,
        building.typeset,
    )
    .map(|event| vec![event])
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
    suzatary_todo::todos::current(nodes, at, todo)
        .ok_or_else(|| Refusal::not_found(format!("no todo with id {} on the chain", quoted(todo))))
}

/// The typo guard `record` has: some event on the chain must already mention the todo.
fn known(nodes: &[Node], todo: &str) -> Result<(), Refusal> {
    if nodes
        .iter()
        .filter_map(|node| node.event())
        .any(|event| event.todo().as_str() == todo)
    {
        Ok(())
    } else {
        Err(Refusal::not_found(format!(
            "unknown todo id {} — no event on the chain mentions it",
            quoted(todo)
        )))
    }
}

/// The ending of `todo` and the levels its moves write.
fn ending(
    chain: &str,
    sides: &Sides,
    todo: &str,
    how: Ending,
    note: &str,
    building: &Building<'_>,
) -> Result<Vec<TodoEvent>, Refusal> {
    known(&sides.0, todo)?;
    let (event, levels) = situations::ended(
        sides,
        todo,
        how,
        note,
        &situations::Closing {
            chain,
            now: building.now,
            actor: building.by.actor(),
            untrusted: building.untrusted,
            typeset: building.typeset,
        },
    )?;
    Ok(std::iter::once(event).chain(levels).collect())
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

/// The acts in order, never empty, deserialisation included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Literal)]
#[literal(crate = prodrome_data, rename = "Changes", new = Changeset::stored)]
#[serde(try_from = "RawChangeset", into = "RawChangeset")]
pub struct Changeset {
    chain: String,
    acts: Vec<Act>,
}

/// The shape on a stored line, and the only thing [`Changeset`] parses from.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct RawChangeset {
    chain: String,
    acts: Vec<Act>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "a changeset names at least one act — add, update, complete, cancel, reopen, tend, reprice, \
     situation, moves, members or note"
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

impl TryFrom<RawChangeset> for Changeset {
    type Error = NoActs;
    fn try_from(raw: RawChangeset) -> Result<Self, NoActs> {
        Self::new(raw.chain, raw.acts)
    }
}

impl From<Changeset> for RawChangeset {
    fn from(changeset: Changeset) -> RawChangeset {
        RawChangeset {
            chain: changeset.chain,
            acts: changeset.acts,
        }
    }
}

/// Every act as its events, the one build pass the diff, the proposal check and the tap share.
pub fn events_of(
    changeset: &Changeset,
    chain: &Preview,
    building: &Building<'_>,
) -> Result<Vec<TodoEvent>, Refusal> {
    let mut preview = chain.clone();
    let mut built = Vec::with_capacity(changeset.acts().len());
    for (index, act) in changeset.acts().iter().enumerate() {
        for event in act
            .events(changeset.chain(), preview.sides(), building)
            .map_err(|failed| named(index, act, &failed))?
        {
            preview
                .ahead(event.clone())
                .map_err(|failed| named(index, act, &Refusal::internal(failed.to_string())))?;
            built.push(event);
        }
    }
    Ok(built)
}

fn named(index: usize, act: &Act, failed: &Refusal) -> Refusal {
    Refusal::new(
        failed.status(),
        format!(
            "act {} ({} {}) was refused, so nothing was appended: {}",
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

/// The changeset drawn as rows of a diff, or the refusal of an act that no longer builds.
#[must_use]
pub fn shown(
    changeset: &Changeset,
    chain: &Preview,
    building: &Building<'_>,
) -> (Vec<crate::wire::inbox::ProposedObject>, String) {
    match events_of(changeset, chain, building) {
        Ok(built) => (
            crate::secretary::diff::shown(&chain.sides().0, &built),
            String::new(),
        ),
        Err(refusal) => (Vec::new(), refusal.message().to_owned()),
    }
}

/// The `acts` argument: an array of records, since a flat string would be a second grammar.
pub fn acts_of(acts: Option<&Value>) -> Result<Vec<Act>, Refusal> {
    let name = "acts";
    let Some(Value::Array(listed)) = acts else {
        return Err(Refusal::bad_request(format!(
            "{name} must be an array of acts, each one an object with an `act` of add, update, \
             complete, cancel, tend, reprice, situation, moves, members or note"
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

/// `Add(todo, ...)`: a new todo's fields, its price under `priority`.
pub const ADD: Constructor = (
    "Add",
    &[
        "todo",
        "body",
        "rationale",
        "kind",
        "category",
        "priority",
        "detail",
        "waiting_on",
    ],
);
/// An add with a [`Provenance`]: a shipped kind's fields are frozen, so it prints as a kind of
/// its own and every `Add` already stored reads as it did.
pub const ADD_FROM: Constructor = (
    "AddFrom",
    &[
        "todo",
        "body",
        "rationale",
        "kind",
        "category",
        "priority",
        "detail",
        "waiting_on",
        "source",
        "created",
        "parent",
    ],
);
/// `Update(todo, ...)`: each field `None` where it is kept.
pub const UPDATE: Constructor = (
    "Update",
    &[
        "todo",
        "body",
        "detail",
        "detail_append",
        "rationale",
        "priority",
        "waiting_on",
        "clear_waiting_on",
        "category",
        "subtodos",
        "defer_to",
    ],
);
pub const COMPLETE: Constructor = ("Complete", &["todo", "note"]);
pub const CANCEL: Constructor = ("Cancel", &["todo", "note"]);
pub const REOPEN: Constructor = ("Reopen", &["todo", "note"]);
pub const TEND: Constructor = ("Tend", &["todo", "note"]);
pub const REPRICE: Constructor = ("Reprice", &["todo", "priority", "rationale"]);
/// `Situation(situation, title, component, level, why)`: a situation declared at a percentage level.
pub const SITUATION: Constructor = (
    "Situation",
    &["situation", "title", "component", "level", "why"],
);
/// `Moves(todo, moves, due, why)`: edits to a todo's moves, and its deadline where one is named.
pub const MOVES: Constructor = ("Moves", &["todo", "moves", "due", "why"]);
/// `Members(group, add, remove)`: the todos to attach to a group and to detach from it.
pub const MEMBERS: Constructor = ("Members", &["group", "add", "remove"]);

/// A stored `Update`.
fn updated(fields: Fields<'_>) -> Result<Act, ProdromeError> {
    Ok(Act::Update {
        todo: fields.get("todo")?,
        fields: TodoPatch {
            body: fields.get("body")?,
            detail: fields.get("detail")?,
            detail_append: fields.get("detail_append")?,
            rationale: fields.get("rationale")?,
            price: fields.get("priority")?,
            waiting_on: fields.get("waiting_on")?,
            clear_waiting_on: fields.get("clear_waiting_on")?,
            category: fields.get("category")?,
            subtodos: fields.get("subtodos")?,
            defer_to: fields.get("defer_to")?,
        },
    })
}

// By hand: its reads refuse as `Fields` does.
impl Literal for Act {
    fn to_value(&self) -> LiteralValue {
        let noted = |signature, todo: &String, note: &String| {
            record(signature, vec![todo.to_value(), note.to_value()])
        };
        match self {
            Act::Add { todo, fields, from } => {
                let mut values = vec![
                    todo.to_value(),
                    fields.body.to_value(),
                    fields.rationale.to_value(),
                    fields.kind.to_value(),
                    fields.category.to_value(),
                    fields.price.to_value(),
                    fields.detail.to_value(),
                    fields.waiting_on.to_value(),
                ];
                if *from == Provenance::default() {
                    record(ADD, values)
                } else {
                    values.extend([
                        from.source.to_value(),
                        from.created.to_value(),
                        from.parent.to_value(),
                    ]);
                    record(ADD_FROM, values)
                }
            }
            Act::Update { todo, fields } => record(
                UPDATE,
                vec![
                    todo.to_value(),
                    fields.body.to_value(),
                    fields.detail.to_value(),
                    fields.detail_append.to_value(),
                    fields.rationale.to_value(),
                    fields.price.to_value(),
                    fields.waiting_on.to_value(),
                    fields.clear_waiting_on.to_value(),
                    fields.category.to_value(),
                    fields.subtodos.to_value(),
                    fields.defer_to.to_value(),
                ],
            ),
            Act::Complete { todo, note } => noted(COMPLETE, todo, note),
            Act::Cancel { todo, note } => noted(CANCEL, todo, note),
            Act::Reopen { todo, note } => noted(REOPEN, todo, note),
            Act::Tend { todo, note } => noted(TEND, todo, note),
            Act::Reprice {
                todo,
                priority,
                rationale,
            } => record(
                REPRICE,
                vec![todo.to_value(), priority.to_value(), rationale.to_value()],
            ),
            Act::Situation {
                situation,
                title,
                component,
                level,
                why,
            } => record(
                SITUATION,
                vec![
                    situation.to_value(),
                    title.to_value(),
                    component.to_value(),
                    level.to_value(),
                    why.to_value(),
                ],
            ),
            Act::Moves {
                todo,
                moves,
                due,
                why,
            } => record(
                MOVES,
                vec![
                    todo.to_value(),
                    moves.to_value(),
                    due.to_value(),
                    why.to_value(),
                ],
            ),
            Act::Members { group, add, remove } => record(
                MEMBERS,
                vec![group.to_value(), add.to_value(), remove.to_value()],
            ),
            Act::Note { todo, saying } => saying.stored(todo),
        }
    }

    fn from_value(value: &LiteralValue) -> Result<Self, ProdromeError> {
        let noted = |signature| -> Result<(String, String), ProdromeError> {
            let fields = Fields::of(value, signature)?;
            Ok((fields.get("todo")?, fields.get("note")?))
        };
        let added = |fields: &Fields<'_>, from| -> Result<Act, ProdromeError> {
            Ok(Act::Add {
                todo: fields.get("todo")?,
                fields: TodoFields {
                    body: fields.get("body")?,
                    rationale: fields.get("rationale")?,
                    kind: fields.get("kind")?,
                    category: fields.get("category")?,
                    price: fields.get("priority")?,
                    detail: fields.get("detail")?,
                    waiting_on: fields.get("waiting_on")?,
                },
                from,
            })
        };
        Ok(match arm(value)? {
            "Add" => added(&Fields::of(value, ADD)?, Provenance::default())?,
            "AddFrom" => {
                let fields = Fields::of(value, ADD_FROM)?;
                let from = Provenance {
                    source: fields.get("source")?,
                    created: fields.get("created")?,
                    parent: fields.get("parent")?,
                };
                added(&fields, from)?
            }
            "Update" => updated(Fields::of(value, UPDATE)?)?,
            "Complete" => {
                let (todo, note) = noted(COMPLETE)?;
                Act::Complete { todo, note }
            }
            "Cancel" => {
                let (todo, note) = noted(CANCEL)?;
                Act::Cancel { todo, note }
            }
            "Reopen" => {
                let (todo, note) = noted(REOPEN)?;
                Act::Reopen { todo, note }
            }
            "Tend" => {
                let (todo, note) = noted(TEND)?;
                Act::Tend { todo, note }
            }
            "Reprice" => {
                let fields = Fields::of(value, REPRICE)?;
                Act::Reprice {
                    todo: fields.get("todo")?,
                    priority: fields.get("priority")?,
                    rationale: fields.get("rationale")?,
                }
            }
            "Situation" => {
                let fields = Fields::of(value, SITUATION)?;
                Act::Situation {
                    situation: fields.get("situation")?,
                    title: fields.get("title")?,
                    component: fields.get("component")?,
                    level: fields.get("level")?,
                    why: fields.get("why")?,
                }
            }
            "Moves" => {
                let fields = Fields::of(value, MOVES)?;
                Act::Moves {
                    todo: fields.get("todo")?,
                    moves: fields.get("moves")?,
                    due: fields.get("due")?,
                    why: fields.get("why")?,
                }
            }
            "Members" => {
                let fields = Fields::of(value, MEMBERS)?;
                Act::Members {
                    group: fields.get("group")?,
                    add: fields.get("add")?,
                    remove: fields.get("remove")?,
                }
            }
            "Note" | "ReviseNote" | "RetireNote" => {
                let (todo, saying) = Saying::of_stored(value)?;
                Act::Note { todo, saying }
            }
            other => return Err(no_arm("Act", other)),
        })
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
    fn an_act_round_trips_and_names_itself() {
        let act = Act::Add {
            todo: "permitfiling".to_owned(),
            fields: TodoFields {
                body: "File the permit renewal".to_owned(),
                rationale: "A real consequence within weeks.".to_owned(),
                kind: "todo".to_owned(),
                category: String::new(),
                price: Price::Flat { percent: 40 },
                detail: String::new(),
                waiting_on: String::new(),
            },
            from: Provenance::default(),
        };
        let printed = serde_json::to_string(&act).expect("an act serialises");
        assert!(printed.contains(r#""act":"add""#), "{printed}");
        assert!(printed.contains(r#""how":"flat""#), "{printed}");
        let read: Act = serde_json::from_str(&printed).expect("and reads back");
        assert_eq!(read, act);
    }

    #[test]
    fn a_changeset_with_no_acts_is_refused_everywhere() {
        assert_eq!(Changeset::new("life", Vec::new()).unwrap_err(), NoActs);
        assert!(serde_json::from_str::<Changeset>(r#"{"chain":"life","acts":[]}"#).is_err());
        let one: Changeset = serde_json::from_str(
            r#"{"chain":"life","acts":[{"act":"complete","todo":"x","note":""}]}"#,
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
            matches!(&listed[0], Act::Add { from, .. } if from.parent.as_deref() == Some("audit")),
            "{listed:?}"
        );
    }

    #[test]
    fn a_reprice_can_make_a_chore_recur() {
        let listed = acts_of(
            args(
                r#"{"acts": [{"act": "reprice", "todo": "brush", "recur_every_days": 60,
                             "cycle_from_priority": "100%", "cycle_to_priority": "30%",
                             "rationale": "Vinegar it every two months."}]}"#,
            )
            .get("acts"),
        )
        .expect("one act");
        let cycle = suzatary_record::todo::Cycle {
            days: 60,
            from_percent: 100,
            to_percent: 30,
        };
        assert!(
            matches!(&listed[0], Act::Reprice { priority: Price::Recur(read), .. } if *read == cycle),
            "{listed:?}"
        );
        let printed = serde_json::to_string(&listed[0]).expect("an act serialises");
        assert!(
            printed.contains(r#""how":"recur","days":60,"from_percent":100,"to_percent":30"#),
            "{printed}"
        );
        assert_eq!(
            serde_json::from_str::<Act>(&printed).expect("and reads back"),
            listed[0]
        );

        let at = Datetime::new(2026, 9, 26, 12, 0, 0, 0).expect("an instant");
        let brush = authoring::build_todo(
            &NewTodo {
                todo: "brush".to_owned(),
                fields: TodoFields {
                    body: "Vinegar the toothbrush".to_owned(),
                    rationale: "A habit.".to_owned(),
                    kind: "todo".to_owned(),
                    category: String::new(),
                    price: Price::Flat { percent: 80 },
                    detail: String::new(),
                    waiting_on: String::new(),
                },
                source: None,
                subtodos: Vec::new(),
            },
            suzatary_base::zone::Moment {
                at,
                zone: suzatary_base::zone::Zone::UTC,
            },
            "ada",
            &Waits::empty("life"),
            &Parses,
        )
        .expect("a todo");
        let untrusted = prodrome_data::policy::Untrusted::none();
        let building = Building {
            now: suzatary_base::zone::Moment {
                at,
                zone: suzatary_base::zone::Zone::UTC,
            },
            by: Writer::Assistant,
            untrusted: &untrusted,
            typeset: &Parses,
        };
        let (rows, problem) = shown(
            &Changeset::new("life", listed.clone()).expect("one act"),
            &Preview::chain(std::slice::from_ref(&brush)),
            &building,
        );
        assert_eq!(problem, "");
        assert_eq!(rows[0].act.word(), "repriced");
        let priced = rows[0]
            .act
            .changes()
            .iter()
            .find(|change| change.field == "priority")
            .expect("the price moved");
        assert_eq!(priced.before, "80%");
        assert_eq!(
            priced.after,
            "80%; every 60 days after a pass, from 100% to 30%"
        );

        let built = listed[0]
            .events("life", Preview::chain(&[brush]).sides(), &building)
            .expect("a reprice");
        let [TodoEvent::Authored(built)] = built.as_slice() else {
            panic!("a reprice is an Authored");
        };
        let spec = &built.payload.spec;
        assert!(
            matches!(spec.out(), prodrome_term::term::TermF::Kernel(prodrome_term::term::KernelF::Recur { todo, .. }) if todo == "brush"),
            "{}",
            prodrome_term::fpl::print_term(spec)
        );
    }

    /// Old cards hold a category and the vocabulary is pinned, so a stored `Add` reads it; no
    /// deployment names one now, and the todo it makes is the todo a card with none makes.
    #[test]
    fn a_stored_add_with_a_category_performs_as_one_with_none() {
        let add = |category: &str| Act::Add {
            todo: "permitfiling".to_owned(),
            fields: TodoFields {
                body: "File the permit renewal".to_owned(),
                rationale: "A real consequence within weeks.".to_owned(),
                kind: "todo".to_owned(),
                category: category.to_owned(),
                price: Price::Flat { percent: 40 },
                detail: String::new(),
                waiting_on: String::new(),
            },
            from: Provenance::default(),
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

    /// Cards written before the second kind left `KINDS` still hold it, and the owner can still tap
    /// them: the stored add performs as a `todo`.
    #[test]
    fn a_stored_add_of_a_former_kind_performs_as_a_todo() {
        let add = |kind: &str| Act::Add {
            todo: "permitfiling".to_owned(),
            fields: TodoFields {
                body: "File the permit renewal".to_owned(),
                rationale: "A real consequence within weeks.".to_owned(),
                kind: kind.to_owned(),
                category: String::new(),
                price: Price::Flat { percent: 40 },
                detail: String::new(),
                waiting_on: String::new(),
            },
            from: Provenance::default(),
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
        let built = |kind: &str| {
            add(kind)
                .events("life", Preview::chain(&[]).sides(), &building)
                .expect("an add builds")
        };
        assert_eq!(built("projectTodo"), built("todo"));
    }

    /// A card that moves a situation a measure writes is refused as the CLI's `--moves` is, by the
    /// one door `authoring::revise_effects`, so the owner is never asked to tap it.
    #[test]
    fn a_moves_card_onto_a_measured_situation_is_refused() {
        let at = Datetime::new(2026, 9, 26, 12, 0, 0, 0).expect("an instant");
        let measured = prodrome_fpl::fpl::mk_after(
            "gym".to_owned(),
            prodrome_fpl::fpl::instant_of(at),
            prodrome_fpl::fpl::mk_flat(1.0).expect("a term"),
            prodrome_fpl::fpl::mk_flat(0.0).expect("a term"),
            None,
        )
        .expect("a term");
        let record = |todo: &str, kind: &str, spec| {
            suzatary_record::record::mk_authored(
                todo,
                at,
                "ada",
                kind,
                at,
                suzatary_record::record::MarkupSource::escaped("A title"),
                spec,
                vec!["Because.".to_owned()],
                "",
                suzatary_record::record::MarkupSource::empty(),
                None,
                Vec::new(),
                Vec::new(),
                "",
            )
            .expect("a record")
        };
        let chain = [
            record(
                "gym",
                "todo",
                prodrome_fpl::fpl::mk_flat(0.7).expect("a term"),
            ),
            record("quietstreet", "situation", measured),
        ];
        let untrusted = prodrome_data::policy::Untrusted::none();
        let building = Building {
            now: suzatary_base::zone::Moment {
                at,
                zone: suzatary_base::zone::Zone::UTC,
            },
            by: Writer::Assistant,
            untrusted: &untrusted,
            typeset: &Parses,
        };
        let moves = Act::Moves {
            todo: "gym".to_owned(),
            moves: "+quietstreet=0.9".to_owned(),
            due: Patch::Keep,
            why: "Going keeps the street quiet.".to_owned(),
        };
        let refused = moves
            .events("life", Preview::chain(&chain).sides(), &building)
            .expect_err("a measured situation takes no move");
        assert!(refused.message().contains("measured term"), "{refused:?}");
    }
}
