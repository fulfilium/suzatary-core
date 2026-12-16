//! What `migrate-stores` does to the conversations' lines: the last reader of the retired kinds
//! of line and of the shapes that store no kind or no carry. Stage 5 of `noshims` deletes it.
//!
//! A retired line is left out. A line with an old form is written again with the form filled
//! as the reader reads it today. Every line that rests on, or names, a line that goes or changes
//! name is written again too, carried from what it stood for, so no summary is asked again. Each
//! slot of a line written again is sealed under a fresh key, since a seal binds its line's head;
//! the keys of the seals it replaces are destroyed once the new lines are placed.

use std::collections::BTreeMap;

use prodrome_data::event::Hash;
use suzatary_base::conversation_id::ConversationId;
use suzatary_conversations::secretary::taint::Taint;
use suzatary_conversations::secretary::turn_shape::TurnShape;
use suzatary_memory::secretary::carried::Carried;
use suzatary_memory::secretary::locked_text::{KeyName, TextKey};
use suzatary_store::store::StoreError;

use crate::secretary::conversations::Conversations;
use crate::secretary::line_event::LineEvent;
use crate::secretary::line_shape::{CodingShape, LineShape, unkinded};
use crate::secretary::transcript::{self, Transcript};

/// What the migration does to one line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    Leave,
    Again,
}

/// What a run counts, as the dry run prints it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counts {
    pub lines: usize,
    pub conversations: usize,
    /// The conversations that hold at least one line that moves.
    pub touched: usize,
    /// Each retired kind of line left out, by its constructor.
    pub left: BTreeMap<&'static str, usize>,
    /// Lines written again, whatever the reason.
    pub again: usize,
    /// Lines written again for an old form: an opening with no kind, a turn with no carry.
    pub unkinded: usize,
    pub uncarried: usize,
    /// Slots sealed again under a fresh key.
    pub sealed: usize,
    /// Slots left as stored: no held key opens them, or the current rules withhold their words.
    pub kept: usize,
    /// Conversations whose lines do not fold; a run refuses while one stands.
    pub unreadable: Vec<ConversationId>,
}

/// A line to write again: its new event, and what its new seals replace.
struct NewLine {
    event: LineEvent,
    fresh: Vec<TextKey>,
    replaced: Vec<(usize, KeyName)>,
}

/// The migration of every conversation's lines, decided and written nowhere.
pub struct Restating {
    moves: BTreeMap<Hash, Move>,
    /// Each line to write again, by the name of its event as stored.
    again: BTreeMap<Hash, NewLine>,
    /// Each line a new seal replaces, with its name, for the destruction of the old keys.
    olds: Vec<(Hash, LineEvent)>,
    pub counts: Counts,
}

impl Restating {
    /// # Errors
    /// A store that does not read, a key store that does not answer, or a line that cannot be
    /// sealed again.
    pub fn read(conversations: Conversations<'_>) -> Result<Self, StoreError> {
        let mut restating = Self {
            moves: BTreeMap::new(),
            again: BTreeMap::new(),
            olds: Vec::new(),
            counts: Counts::default(),
        };
        for (id, read) in transcript::each(conversations)? {
            restating.counts.conversations += 1;
            match read {
                Ok(read) => restating.conversation(conversations, &id, &read)?,
                Err(_) => restating.counts.unreadable.push(id),
            }
        }
        Ok(restating)
    }

    fn conversation(
        &mut self,
        conversations: Conversations<'_>,
        id: &ConversationId,
        read: &Transcript,
    ) -> Result<(), StoreError> {
        let lines = read.lines();
        self.counts.lines += lines.len();
        let position: BTreeMap<&Hash, usize> = lines
            .iter()
            .enumerate()
            .map(|(at, written)| (&written.name, at))
            .collect();
        let named = |at: usize| -> Vec<usize> {
            names(lines[at].line.shape())
                .iter()
                .filter_map(|name| position.get(name).copied())
                .collect()
        };
        let mut moves: Vec<Option<Move>> = lines
            .iter()
            .map(|written| match written_form(written.line.shape()) {
                Form::Retired(_) => Some(Move::Leave),
                Form::Old => Some(Move::Again),
                Form::Current => None,
            })
            .collect();
        loop {
            let mut grown = false;
            for at in 0..lines.len() {
                let moves_after = &moves;
                let rests = lines[at]
                    .rests_on
                    .iter()
                    .copied()
                    .chain(named(at))
                    .any(|earlier| moves_after[earlier].is_some());
                if moves[at].is_none() && rests {
                    moves[at] = Some(Move::Again);
                    grown = true;
                }
            }
            if !grown {
                break;
            }
        }
        if moves.iter().all(Option::is_none) {
            return Ok(());
        }
        self.counts.touched += 1;
        let turn_of: BTreeMap<usize, usize> = (0..)
            .map_while(|turn| read.line_of(turn).map(|at| (at, turn)))
            .collect();
        for (at, written) in lines.iter().enumerate() {
            let Some(motion) = moves[at] else { continue };
            self.moves.insert(written.name, motion);
            if motion == Move::Leave {
                if let Form::Retired(kind) = written_form(written.line.shape()) {
                    *self.counts.left.entry(kind).or_default() += 1;
                }
                continue;
            }
            let (shape, fills) = filled(
                id,
                written.line.shape(),
                turn_of
                    .get(&at)
                    .map(|turn| read.stored().carried[*turn].taint),
            );
            self.counts.again += 1;
            self.counts.unkinded += usize::from(fills == Fill::Kind);
            self.counts.uncarried += usize::from(fills == Fill::Carry);
            let mut held = BTreeMap::new();
            for name in written.line.keys() {
                if let Some(key) = conversations.keys.get(name)? {
                    held.insert(name.clone(), key);
                }
            }
            let restated = written
                .line
                .restated(
                    Carried::From(*written.line.identity(&written.name)),
                    shape,
                    &|name| {
                        held.get(name)
                            .and_then(|key| TextKey::parse(name, key.bytes()))
                    },
                    conversations.entropy,
                )
                .map_err(|why| StoreError::not_appended("lines", why))?;
            self.counts.sealed += restated.fresh.len();
            self.counts.kept += restated.kept;
            if !restated.replaced.is_empty() {
                self.olds.push((written.name, written.line.clone()));
            }
            self.again.insert(
                print(&written.line),
                NewLine {
                    event: restated.line,
                    fresh: restated.fresh,
                    replaced: restated.replaced,
                },
            );
        }
        Ok(())
    }

    /// What the migration says of each line, by its name.
    pub fn moves(&self) -> impl Iterator<Item = (Hash, Move)> + '_ {
        self.moves.iter().map(|(name, motion)| (*name, *motion))
    }

    /// The line written again for `line` as stored, its names of other lines taken through
    /// `renamed`; `line` itself where the migration does not write it again.
    #[must_use]
    pub fn event(&self, line: &LineEvent, renamed: &BTreeMap<Hash, Hash>) -> LineEvent {
        match self.again.get(&print(line)) {
            Some(restated) => renamed_by(&restated.event, renamed),
            None => line.clone(),
        }
    }

    /// The keys of every new seal, to keep before the lines are placed.
    pub fn fresh(&self) -> impl Iterator<Item = &TextKey> {
        self.again
            .values()
            .flat_map(|restated| restated.fresh.iter())
    }

    /// Destroy the key of each seal a new line replaced, once every other holder of its words is
    /// emptied.
    ///
    /// # Errors
    /// A copy of the words that could not be emptied: its key stays.
    pub fn destroy_replaced(&self, conversations: Conversations<'_>) -> Result<usize, StoreError> {
        let replaced: Vec<(&LineEvent, usize, &KeyName)> = self
            .olds
            .iter()
            .filter_map(|(_, old)| self.again.get(&print(old)).map(|restated| (old, restated)))
            .flat_map(|(old, restated)| {
                restated
                    .replaced
                    .iter()
                    .map(move |(slot, key)| (old, *slot, key))
            })
            .collect();
        transcript::destroy_keys(
            conversations,
            self.olds.iter().map(|(name, line)| (name, line)),
            replaced,
        )
    }
}

fn print(line: &LineEvent) -> Hash {
    prodrome_data::event::event_id(line)
}

/// What a line's shape is to the migration.
enum Form {
    /// A retired kind of line, by its constructor.
    Retired(&'static str),
    /// A shape that stores no kind or no carry.
    Old,
    Current,
}

fn written_form(shape: &LineShape) -> Form {
    match shape {
        LineShape::MemorySeen { .. }
        | LineShape::Session { .. }
        | LineShape::Kept { .. }
        | LineShape::Unheard { .. }
        | LineShape::Coding {
            session: CodingShape::Unlinked { .. },
            ..
        } => Form::Retired(shape.name()),
        LineShape::Opened { kind: None, .. }
        | LineShape::Said {
            turn: TurnShape::Model { carries: None, .. } | TurnShape::Tool { carries: None, .. },
            ..
        } => Form::Old,
        LineShape::Opened { .. }
        | LineShape::SetUp { .. }
        | LineShape::Titled { .. }
        | LineShape::Said { .. }
        | LineShape::Proposed { .. }
        | LineShape::Reviewed { .. }
        | LineShape::ReviewFailed { .. }
        | LineShape::Stopped { .. }
        | LineShape::Rewound { .. }
        | LineShape::Scoped { .. }
        | LineShape::Coding { .. }
        | LineShape::Erased { .. }
        | LineShape::Resealed { .. }
        | LineShape::Began { .. }
        | LineShape::Again { .. } => Form::Current,
    }
}

/// Which old form a shape had filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fill {
    Kind,
    Carry,
    Nothing,
}

/// The shape of a line of `id` with its old form filled as the reader reads it today: an opening's
/// kind off its conversation's id, a turn's carry off the fold's answer for the turn.
fn filled(id: &ConversationId, shape: &LineShape, carried: Option<Taint>) -> (LineShape, Fill) {
    let carry = carried.unwrap_or(Taint::Tainted);
    match shape.clone() {
        LineShape::Opened { model, kind: None } => (
            LineShape::Opened {
                model,
                kind: Some(unkinded(id)),
            },
            Fill::Kind,
        ),
        LineShape::Said {
            turn:
                TurnShape::Model {
                    calls,
                    carries: None,
                },
            by,
            saying,
        } => (
            LineShape::Said {
                turn: TurnShape::Model {
                    calls,
                    carries: Some(carry),
                },
                by,
                saying,
            },
            Fill::Carry,
        ),
        LineShape::Said {
            turn:
                TurnShape::Tool {
                    verb,
                    outcome,
                    files,
                    carries: None,
                },
            by,
            saying,
        } => (
            LineShape::Said {
                turn: TurnShape::Tool {
                    verb,
                    outcome,
                    files,
                    carries: Some(carry),
                },
                by,
                saying,
            },
            Fill::Carry,
        ),
        other => (other, Fill::Nothing),
    }
}

/// The names of other lines that a shape holds.
fn names_mut(shape: &mut LineShape) -> Vec<&mut Hash> {
    match shape {
        LineShape::Again { question, .. } => vec![question],
        LineShape::Began { covers, .. } => {
            covers.iter_mut().map(|covered| &mut covered.line).collect()
        }
        LineShape::Opened { .. }
        | LineShape::SetUp { .. }
        | LineShape::Titled { .. }
        | LineShape::Said { .. }
        | LineShape::Proposed { .. }
        | LineShape::Reviewed { .. }
        | LineShape::ReviewFailed { .. }
        | LineShape::Stopped { .. }
        | LineShape::Rewound { .. }
        | LineShape::MemorySeen { .. }
        | LineShape::Session { .. }
        | LineShape::Unheard { .. }
        | LineShape::Kept { .. }
        | LineShape::Scoped { .. }
        | LineShape::Coding { .. }
        | LineShape::Erased { .. }
        | LineShape::Resealed { .. } => Vec::new(),
    }
}

fn names(shape: &LineShape) -> Vec<Hash> {
    names_mut(&mut shape.clone())
        .into_iter()
        .map(|name| *name)
        .collect()
}

/// `line` with each name of another line that its shape holds taken through `renamed`.
fn renamed_by(line: &LineEvent, renamed: &BTreeMap<Hash, Hash>) -> LineEvent {
    let mut shape = line.shape().clone();
    for name in names_mut(&mut shape) {
        if let Some(new) = renamed.get(name) {
            *name = *new;
        }
    }
    line.reshaped(shape)
}
