use prodrome_json::FromJson;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use suzatary_base::opaque::Opaque;
use suzatary_record::context::Reaching;
use suzatary_record::wire::record::SubTodo;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct Link {
    /// `literal` rehashes to it.
    pub hash: String,
    /// None at a genesis.
    pub parents: Vec<String>,
    pub literal: String,
    #[serde(flatten)]
    #[ts(flatten)]
    pub holds: Holds,
}

/// An envelope (a merge, a genesis, a signature) claims no todo, writer or instant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(tag = "holds", rename_all = "lowercase")]
pub enum Holds {
    Envelope {
        kind: String,
    },
    Event {
        kind: String,
        todo: String,
        actor: String,
        /// ISO 8601.
        at: String,
        note: String,
        reverses: Reverses,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Reverses {
    Nothing,
    Undo {
        /// By hash.
        of: String,
    },
    /// Re-applies what the undo `of` undid.
    Redo {
        /// By hash.
        of: String,
    },
}

impl From<Option<crate::authoring::Reversal>> for Reverses {
    fn from(reversal: Option<crate::authoring::Reversal>) -> Self {
        use crate::authoring::Reversal;
        match reversal {
            None => Self::Nothing,
            Some(Reversal::Undo { of }) => Self::Undo { of: of.to_hex() },
            Some(Reversal::Redo { of }) => Self::Redo { of: of.to_hex() },
        }
    }
}

/// The message a todo was authored from; `""` where its era recorded nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub struct AuthoredSource {
    pub sender: String,
    pub subject: String,
    /// ISO 8601, date only.
    pub date: String,
    /// A prefix of the canonical hash; `/api/mail/message/<hash>` resolves it.
    pub hash: String,
    pub thread_id: String,
    pub message_id: String,
}

/// The prose fields as typst draws them; the page shows the source beside any that is not drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub struct Rich {
    pub body: FieldDrawing,
    pub detail: FieldDrawing,
    pub rationale: FieldDrawing,
    /// From string source.
    pub waiting_on: FieldDrawing,
}

/// How far typst is with one text. Its `name` is what the rendered-HTML
/// tabulation files the text under ([`crate::template::Template::key`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum FieldDrawing {
    /// Never drawn: the field is absent, or its writer is untrusted.
    Source,
    /// Not compiled yet.
    Awaited {
        name: String,
    },
    Drawn {
        name: String,
        html: String,
    },
    /// Typst refused this text.
    Failed {
        name: String,
    },
}

impl FieldDrawing {
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Source => None,
            Self::Awaited { name } | Self::Drawn { name, .. } | Self::Failed { name } => Some(name),
        }
    }

    /// The name and the HTML of a drawn text.
    #[must_use]
    pub fn drawn(&self) -> Option<(&str, &str)> {
        match self {
            Self::Drawn { name, html } => Some((name, html)),
            Self::Source | Self::Awaited { .. } | Self::Failed { .. } => None,
        }
    }
}

/// A decision is a choice awaiting the owner's tap, never a todo on a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Block {
    Decision,
    /// `todo`, or the name of a kind an old record stored.
    Todo {
        name: String,
    },
}

impl Block {
    #[must_use]
    pub fn of(name: &str) -> Self {
        match name {
            "decision" => Self::Decision,
            other => Self::Todo {
                name: other.to_owned(),
            },
        }
    }

    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Decision => "decision",
            Self::Todo { name } => name,
        }
    }
}

/// A todo's content as the confirmed fold sees it. `""` is absent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromJson, TS)]
pub struct Authored {
    pub rich: Rich,
    pub block: Block,
    /// ISO 8601 date only.
    pub created: String,
    /// Typst markup.
    pub body: String,
    /// [`suzatary_base::escape::markup_text`] of the markup, never rendered.
    pub text: String,
    /// Typst markup.
    pub detail: String,
    /// Typst string source.
    pub waiting_on: String,
    /// The `//` comment above the priority, line by line.
    pub rationale: Vec<String>,
    /// The todo's spec in force, printed by [`suzatary_base::term_json::to_json`]: a later write of
    /// the spec leaves the record. Of two written apart it is the one of the least object name.
    #[ts(type = "SpecNode | null")]
    pub spec: Option<Opaque>,
    pub actor: String,
    /// ISO 8601.
    pub at: String,
    pub source: Option<AuthoredSource>,
    pub subtodos: Vec<SubTodo>,
}

/// The `From` matches `Outcome` with no wildcard, so a new binding fails the build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, FromJson, TS)]
#[serde(rename_all = "lowercase")]
pub enum EntryState {
    Open,
    Completed,
    Cancelled,
}

impl From<Option<prodrome_term::fpl::Outcome>> for EntryState {
    fn from(outcome: Option<prodrome_term::fpl::Outcome>) -> Self {
        match outcome {
            None => EntryState::Open,
            Some(prodrome_term::fpl::Outcome::Completed(_)) => EntryState::Completed,
            Some(prodrome_term::fpl::Outcome::Cancelled(_)) => EntryState::Cancelled,
        }
    }
}

/// What an untrusted actor's event would bind where the confirmed fold disagrees; `""` agrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub enum ClaimedState {
    #[serde(rename = "")]
    Agrees,
    #[serde(rename = "completed")]
    Completed,
    #[serde(rename = "cancelled")]
    Cancelled,
}

impl From<Option<prodrome_term::fpl::Outcome>> for ClaimedState {
    fn from(claim: Option<prodrome_term::fpl::Outcome>) -> Self {
        match claim {
            None => ClaimedState::Agrees,
            Some(prodrome_term::fpl::Outcome::Completed(_)) => ClaimedState::Completed,
            Some(prodrome_term::fpl::Outcome::Cancelled(_)) => ClaimedState::Cancelled,
        }
    }
}

/// A number in [0, 1] (low is urgent), or `"absent"` for `∅`; `null` where it does not link.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, FromJson, TS)]
#[serde(untagged)]
pub enum Fulfillment {
    Number(f64),
    Absent(Absent),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub enum Absent {
    #[serde(rename = "absent")]
    Absent,
}

impl Fulfillment {
    /// `None` where it does not link.
    #[must_use]
    pub fn of<E>(value: Result<Option<f64>, E>) -> Option<Fulfillment> {
        value.ok().map(Fulfillment::of_value)
    }

    #[must_use]
    pub fn of_value(value: Option<f64>) -> Fulfillment {
        value.map_or(Fulfillment::Absent(Absent::Absent), Fulfillment::Number)
    }

    /// `None` for `∅`.
    #[must_use]
    pub fn number(self) -> Option<f64> {
        match self {
            Fulfillment::Number(value) => Some(value),
            Fulfillment::Absent(Absent::Absent) => None,
        }
    }
}

/// The loop a todo is on at the reading's instant: the path from the todo back to it, and the
/// sentence that names it and the revise that ends it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub struct Loop {
    pub from: String,
    pub steps: Vec<LoopStep>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub struct LoopStep {
    pub to: String,
    pub read: LoopRead,
}

/// How a step's reference reads the todo it names: at the same instant, or at another time, so
/// every spec that todo has had counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub enum LoopRead {
    #[serde(rename = "same-instant")]
    SameInstant,
    #[serde(rename = "moved")]
    Moved,
}

impl Loop {
    #[must_use]
    pub fn of(looped: prodrome_reading::view::Loop<'_>) -> Loop {
        let home = prodrome_reading::fold::prodrome_of(looped.home.as_ref());
        Loop {
            from: looped.path.from.shown_from(&home),
            steps: looped
                .path
                .steps
                .iter()
                .map(|step| LoopStep {
                    to: step.to.shown_from(&home),
                    read: match step.read {
                        prodrome_fpl::fpl::Read::SameInstant => LoopRead::SameInstant,
                        prodrome_fpl::fpl::Read::Moved => LoopRead::Moved,
                    },
                })
                .collect(),
            text: looped.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromJson, TS)]
pub struct Entry {
    pub todo: String,
    /// The binding a list files it under: open while any candidate is.
    pub state: EntryState,
    /// One unless the state is in conflict.
    pub states: Vec<EntryState>,
    /// `""` while open.
    pub at: String,
    /// Shown, never applied.
    pub claimed: ClaimedState,
    /// `null` where it does not link.
    pub value: Option<Fulfillment>,
    /// The loop it is on, where it is on one: its `value` is then `"absent"`.
    #[serde(rename = "loop")]
    #[ts(rename = "loop")]
    pub on_loop: Option<Loop>,
    /// Why it does not link, in the library's words; `""` where it links.
    pub unlinked: String,
    /// A pass restarts its price (`Tended`, "Did it") rather than completing it.
    pub recurring: bool,
    /// Provisional content, or a claim the trusted fold refuses.
    pub unconfirmed: bool,
    /// The situations its effects name, in id order: what doing it moves, priced or not.
    pub moves: Vec<String>,
    /// Registers with more than one live write, by hash. An entry in conflict is not here: its own
    /// `standing` says it.
    #[ts(type = "Record<string, string[]>")]
    pub conflicts: BTreeMap<String, Vec<String>>,
    /// `null` for a todo never authored; under a conflict, the first of `candidates`.
    pub authored: Option<Authored>,
    /// By object name, where the content is in conflict; else empty.
    pub candidates: Vec<Authored>,
    /// In causal order, by hash.
    pub stream: Vec<String>,
    pub noted: Vec<Reaching>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromJson, TS)]
pub struct Neighbour {
    pub todo: String,
    pub state: EntryState,
    pub value: Option<Fulfillment>,
    /// As [`Entry`]'s.
    #[serde(rename = "loop")]
    #[ts(rename = "loop")]
    pub on_loop: Option<Loop>,
    /// As [`Entry`]'s.
    pub unlinked: String,
    pub unconfirmed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS, schemars::JsonSchema)]
pub struct FieldChange {
    pub field: String,
    /// `""` for the first record.
    pub before: String,
    pub after: String,
}

/// A group's change of calibration, in the history of a member it holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct Calibrated {
    pub group: String,
    pub object: String,
    pub actor: String,
    /// ISO 8601.
    pub at: String,
    pub changes: Vec<FieldChange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum GroupBy {
    All,
    Root,
    Urgency,
    Unattached,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Worth {
    Value(f64),
    Absent,
    /// The Prodrome's sentence for each todo a `Ref` names that the set does not hold.
    Unknown(String),
    #[serde(rename = "loop")]
    OnLoop(Loop),
}

/// One node of the list's tree; `term` prints what was evaluated, children ascend.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum TreeNode {
    Group {
        by: GroupBy,
        /// `""` for `All`, the root's id for `Root`.
        label: String,
        worth: Worth,
        term: String,
        children: Vec<TreeNode>,
    },
    /// A situation: its worth is its level.
    Situation {
        todo: String,
        /// Plain text.
        title: String,
        worth: Worth,
        term: String,
        children: Vec<TreeNode>,
    },
    /// `Ref(todo)`, its subtodos as children.
    Todo {
        todo: String,
        /// Plain text.
        title: String,
        worth: Worth,
        term: String,
        children: Vec<TreeNode>,
    },
}
