//! What a note act says about the entries of a todo: a new entry, a revision of one, or its
//! retirement.

use prodrome_data::event::Hash;
use prodrome_data::literal::codec::{Constructor, Fields, Literal as _, arm, no_arm, record};
use prodrome_data::literal::{ProdromeError, Value};
use prodrome_todo::event::{EntryKind, Word as _};
use serde::{Deserialize, Serialize};
use suzatary_base::capability::Typeset;
use suzatary_base::refusal::{Refusal, shown};
use suzatary_record::entries::{self, Noting};
use suzatary_todo::authoring::admitted;

/// The three things a card does to the entries of a todo, as the card stores them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "how", rename_all = "snake_case")]
pub enum Saying {
    /// A new entry of this kind, named by its todo, kind and words.
    New { kind: String, words: String },
    /// New words, and a kind, for the entry in force that `entry` names.
    Revise {
        entry: String,
        kind: String,
        words: String,
    },
    /// The entry in force that `entry` names no longer reaches the todos below.
    Retire { entry: String },
}

/// `Note(todo, kind, words)`: a new entry on a todo, named by its todo, kind and words.
pub const NOTE: Constructor = ("Note", &["todo", "kind", "words"]);
/// `ReviseNote(todo, entry, kind, words)`: new words for an entry in force.
pub const REVISE_NOTE: Constructor = ("ReviseNote", &["todo", "entry", "kind", "words"]);
/// `RetireNote(todo, entry)`: an entry in force stops reaching the todos below.
pub const RETIRE_NOTE: Constructor = ("RetireNote", &["todo", "entry"]);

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

impl Saying {
    /// The literal of the act on `todo`: one constructor for each thing said.
    pub(crate) fn stored(&self, todo: &str) -> Value {
        let todo = todo.to_owned().to_value();
        match self {
            Saying::New { kind, words } => {
                record(NOTE, vec![todo, kind.to_value(), words.to_value()])
            }
            Saying::Revise { entry, kind, words } => record(
                REVISE_NOTE,
                vec![todo, entry.to_value(), kind.to_value(), words.to_value()],
            ),
            Saying::Retire { entry } => record(RETIRE_NOTE, vec![todo, entry.to_value()]),
        }
    }

    /// The todo and the saying that a stored literal holds.
    pub(crate) fn of_stored(value: Value) -> Result<(String, Saying), ProdromeError> {
        Ok(match arm(&value)?.to_owned().as_str() {
            "Note" => {
                let mut fields = Fields::of(value, NOTE)?;
                (
                    fields.get("todo")?,
                    Saying::New {
                        kind: fields.get("kind")?,
                        words: fields.get("words")?,
                    },
                )
            }
            "ReviseNote" => {
                let mut fields = Fields::of(value, REVISE_NOTE)?;
                (
                    fields.get("todo")?,
                    Saying::Revise {
                        entry: fields.get("entry")?,
                        kind: fields.get("kind")?,
                        words: fields.get("words")?,
                    },
                )
            }
            "RetireNote" => {
                let mut fields = Fields::of(value, RETIRE_NOTE)?;
                (
                    fields.get("todo")?,
                    Saying::Retire {
                        entry: fields.get("entry")?,
                    },
                )
            }
            other => return Err(no_arm("Act", other)),
        })
    }
}
