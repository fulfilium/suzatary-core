//! What a note act says about the entries of a todo: a new entry, a revision of one, or its
//! retirement.

use prodrome_data::event::Hash;
use prodrome_data::literal::codec::Literal;
use prodrome_todo::event::{EntryKind, Word as _};
use serde::{Deserialize, Serialize};
use suzatary_base::capability::Typeset;
use suzatary_base::refusal::{Refusal, shown};
use suzatary_record::entries::{self, Noting};
use suzatary_todo::authoring::admitted;

/// The three things a card does to the entries of a todo, as the card stores them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Literal)]
#[serde(tag = "how", rename_all = "snake_case")]
#[literal(crate = prodrome_data)]
pub enum Saying {
    /// A new entry of this kind, named by its todo, kind and words.
    #[literal(rename = "Note")]
    New { kind: String, words: String },
    /// New words, and a kind, for the entry in force that `entry` names.
    #[literal(rename = "ReviseNote")]
    Revise {
        entry: String,
        kind: String,
        words: String,
    },
    /// The entry in force that `entry` names no longer reaches the todos below.
    #[literal(rename = "RetireNote")]
    Retire { entry: String },
}

/// What a note act says on one todo, which reaches the todos below it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Literal)]
#[literal(crate = prodrome_data)]
pub struct Remark {
    pub todo: String,
    #[literal(sum)]
    pub saying: Saying,
}

/// What a model writes: a retirement names its entry and nothing else, a revision names its entry
/// beside kind and words, and a new entry names kind and words.
#[derive(Deserialize, schemars::JsonSchema)]
pub(crate) struct Said {
    entry: Option<String>,
    kind: Option<String>,
    words: Option<String>,
    #[serde(default)]
    retire: bool,
}

impl Said {
    pub(crate) fn saying(self) -> Result<Saying, Refusal> {
        match (self.entry, self.kind, self.words, self.retire) {
            (None, Some(kind), Some(words), false) => Ok(Saying::New { kind, words }),
            (Some(entry), Some(kind), Some(words), false) => {
                Ok(Saying::Revise { entry, kind, words })
            }
            (Some(entry), None, None, true) => Ok(Saying::Retire { entry }),
            _ => Err(Refusal::bad_request(
                "a note names `kind` and `words` for a new entry, `entry`, `kind` and `words` \
                 for a revision, or `entry` and `retire: true` for a retirement",
            )),
        }
    }
}

impl Saying {
    /// The act of the builder that this says on `todo`.
    pub fn noting(&self, todo: &str, typeset: &dyn Typeset) -> Result<Noting, Refusal> {
        let kind = |kind: &str| {
            EntryKind::parse("kind", kind)
                .map_err(|failed| Refusal::bad_request(failed.to_string()))
        };
        let entry = |entry: &str| {
            Hash::new(entry).map_err(|_| {
                Refusal::bad_request(format!(
                    "entry must be the name of an entry, 64 lowercase hex digits, got {}",
                    shown(entry)
                ))
            })
        };
        Ok(match self {
            Saying::New {
                kind: spelled,
                words,
            } => {
                let kind = kind(spelled)?;
                Noting::Record {
                    id: entries::derived(todo, kind, words),
                    kind,
                    words: admitted("words", words, typeset)?,
                }
            }
            Saying::Revise {
                entry: named,
                kind: spelled,
                words,
            } => Noting::Revise {
                id: entry(named)?,
                kind: kind(spelled)?,
                words: admitted("words", words, typeset)?,
            },
            Saying::Retire { entry: named } => Noting::Retire { id: entry(named)? },
        })
    }
}
