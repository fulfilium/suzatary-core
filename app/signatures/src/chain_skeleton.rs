//! A todo chain as a skeleton: each object's name, what it rests on and its size, with what a
//! fold of the chain reads of it without its literal. The `Authored` record and a spec term are
//! content, and the literal of every object is read by a fold (the Prodrome's replica is built
//! from whole objects), so a reading waits for all of them; the order of the fetch is the
//! register frontiers' first.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::{Envelope, Hash};
use prodrome_data::instant::instant_of;
use prodrome_reading::sides::Sided as _;
use prodrome_todo::event::EventKind;
use prodrome_todo::payload::Payload as _;
use serde::{Deserialize, Serialize};
use suzatary_record::record::{ChainEvent, Record};
use suzatary_skeleton::node::parts;
use suzatary_skeleton::prints::Prints;
use suzatary_skeleton::reading::{self, Standing};
use suzatary_skeleton::replica::{Header, Skeletal};
use suzatary_skeleton::skeleton_wire;
use suzatary_store::replica::held::Node as _;
use ts_rs::TS;

/// What a fold of a chain reads of an object without its literal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "node", rename_all = "lowercase")]
pub enum ChainHeader {
    /// An object that carries no event: a genesis, a signature, a key.
    Structure { kind: String },
    /// A body that a todo's calls call.
    Defined,
    /// An event of the todo schema.
    Todo {
        todo: String,
        /// The writer's instant, naive UTC to the microsecond; data, never an order.
        at: String,
        actor: String,
        wrote: Wrote,
    },
}

/// What a todo's event writes, as a fold keys it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "event", rename_all = "lowercase")]
pub enum Wrote {
    Created,
    Completed,
    Cancelled,
    Reopened,
    Tended,
    SpecRevised,
    /// What the todo leaves of `goal` while it is open.
    CostRevised {
        goal: String,
    },
    /// The level of a goal, read over the todos that hold it down.
    GoalRead,
    /// The revision of the entry that this name holds.
    EntryRevised {
        entry: String,
    },
    Authored {
        pricing: Pricing,
    },
}

/// Whether a record carries a spec, which also writes the spec register.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Pricing {
    Priced,
    Unpriced,
}

/// A register of a todo that a write supersedes in.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Register {
    State,
    Spec,
    /// One register for each goal that the todo costs something.
    Cost(String),
    /// One register for each entry, by its name.
    Entry(String),
    Content,
}

impl Wrote {
    /// The registers this event supersedes in; a tending and a creation write none.
    #[must_use]
    pub fn registers(&self) -> Vec<Register> {
        match self {
            Wrote::Created | Wrote::Tended => Vec::new(),
            Wrote::Completed | Wrote::Cancelled | Wrote::Reopened => vec![Register::State],
            Wrote::SpecRevised | Wrote::GoalRead => vec![Register::Spec],
            Wrote::CostRevised { goal } => vec![Register::Cost(goal.clone())],
            Wrote::EntryRevised { entry } => vec![Register::Entry(entry.clone())],
            Wrote::Authored {
                pricing: Pricing::Priced,
            } => vec![Register::Content, Register::Spec],
            Wrote::Authored {
                pricing: Pricing::Unpriced,
            } => vec![Register::Content],
        }
    }
}

impl Header for ChainHeader {
    fn genesis(&self) -> bool {
        matches!(self, ChainHeader::Structure { kind } if kind == "Genesis")
    }
}

skeleton_wire! {
    /// A chain object without its literal.
    ChainNode,
    /// `GET /<chain>/skeleton?since=<heads>`: a chain without literals, under the policy the box
    /// reads it with.
    ChainSkeleton,
    ChainHeader,
    /// Who the box does not believe, as `ObjectsPayload` names them.
    untrusted: Vec<String>,
    /// The key the signatures count under.
    root: Option<String>,
}

/// What a fold of a chain reads of `event`.
#[must_use]
pub fn header_of(event: &ChainEvent) -> ChainHeader {
    let Some(event) = ChainEvent::on_side(event) else {
        return ChainHeader::Defined;
    };
    let wrote = match &event.kind {
        EventKind::Created { .. } => Wrote::Created,
        EventKind::Completed { .. } => Wrote::Completed,
        EventKind::Cancelled { .. } => Wrote::Cancelled,
        EventKind::Reopened { .. } => Wrote::Reopened,
        EventKind::Tended { .. } => Wrote::Tended,
        EventKind::SpecRevised { .. } => Wrote::SpecRevised,
        EventKind::CostRevised(revised) => Wrote::CostRevised {
            goal: revised.goal.to_string(),
        },
        EventKind::GoalRead(_) => Wrote::GoalRead,
        EventKind::EntryRevised(revised) => Wrote::EntryRevised {
            entry: revised.entry.id.to_hex(),
        },
        EventKind::Authored(payload) => Wrote::Authored {
            pricing: pricing(payload),
        },
    };
    ChainHeader::Todo {
        todo: event.header.todo.as_str().to_owned(),
        at: instant_of(event.header.at)
            .format("%Y-%m-%dT%H:%M:%S%.6f")
            .to_string(),
        actor: event.header.actor.as_str().to_owned(),
        wrote,
    }
}

fn pricing(record: &Record) -> Pricing {
    match record.spec() {
        Some(_) => Pricing::Priced,
        None => Pricing::Unpriced,
    }
}

/// One chain object's node, as the box serves it and a tab computes it: its name, what it rests
/// on, its print's size and its header.
#[must_use]
pub fn chain_node(name: &Hash, envelope: &Envelope<ChainEvent>, size: usize) -> ChainNode {
    parts(name, envelope, size, header_of, |kind| {
        ChainHeader::Structure {
            kind: kind.to_owned(),
        }
    })
    .into()
}

type Node = Skeletal<ChainHeader>;

/// The reading of the chain's landed nodes: every object is read by a fold, signatures included,
/// since who is trusted is read off them.
#[must_use]
pub fn standing<'r>(landed: &[&'r Node], prints: &'r Prints) -> Standing<'r, ChainHeader> {
    reading::standing(landed.iter().copied(), prints, |_| true)
}

/// The nodes a reading lacks, in two parts to fetch in turn: the objects every reading needs
/// (structure, definitions) and the frontier of each register of each todo, then the writes a
/// later write superseded.
#[must_use]
pub fn lacking_first<'r>(
    landed: &[&'r Node],
    prints: &'r Prints,
) -> (Vec<&'r Node>, Vec<&'r Node>) {
    let Standing::Fetching(lacking) = standing(landed, prints) else {
        return (Vec::new(), Vec::new());
    };
    let first = frontiers(landed);
    lacking.into_iter().partition(|node| match node.header() {
        ChainHeader::Structure { .. } | ChainHeader::Defined => true,
        ChainHeader::Todo { .. } => first.contains(node.name()),
    })
}

/// The writes of each register of each todo that no later write to it rests on.
fn frontiers<'r>(landed: &[&'r Node]) -> BTreeSet<&'r Hash> {
    let nodes: BTreeMap<&Hash, &Node> = landed.iter().map(|n| (n.name(), *n)).collect();
    let mut groups: BTreeMap<(&str, Register), BTreeSet<&Hash>> = BTreeMap::new();
    for node in landed {
        if let ChainHeader::Todo { todo, wrote, .. } = node.header() {
            for register in wrote.registers() {
                groups
                    .entry((todo.as_str(), register))
                    .or_default()
                    .insert(node.name());
            }
        }
    }
    groups
        .values()
        .flat_map(|group| reading::above(&nodes, group))
        .collect()
}
