//! The conversations' stores as one value: the lines, a prodrome at the [`LineEvent`] schema whose
//! words are locked, the keys that open them, box-local and never pushed, where a new key comes
//! from, and every other holder of the words an erasure empties ([`suzatary_memory::secretary::holder`]).
//! A line is written through [`crate::secretary::transcript::push`] alone, which keeps each key
//! before the line that names it is appended: an orphan key opens nothing.

use crate::secretary::held_lines::{HeldLines, TheBox};
use crate::secretary::line_event::LineEvent;
use crate::secretary::opened::Opened;
use crate::secretary::spoken::Plain;
use crate::secretary::transcript;
use crate::timings::{Phase, timed};
use suzatary_base::capability::{Datetime, Entropy};
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::refusal::{Refusal, Status};
use suzatary_conversations::secretary::model::Model;
use suzatary_conversations::secretary::model_sessions::ModelSessions;
use suzatary_conversations::secretary::store;
use suzatary_conversations::secretary::store::{Entry, Stored};
use suzatary_memory::secretary::locked_text::{KeyName, TextKey};
use suzatary_memory::secretary::render_cache::RenderCache;
use suzatary_memory::secretary::words::{Gone, Words};
use suzatary_store::store::{Doc, Gets, Prodrome, Reads, StoreError};

#[derive(Clone, Copy)]
pub struct Conversations<'a> {
    /// Every line, its shape in the clear and its words locked.
    pub lines: &'a dyn Prodrome<LineEvent>,
    /// The key of every slot of words not erased, by name.
    pub keys: &'a dyn Doc<KeyName, TextKey>,
    pub entropy: &'a dyn Entropy,
    /// What the box keeps of the HTML the words were rendered to, emptied of a slot's copies
    /// before its key is destroyed.
    pub renders: &'a dyn RenderCache,
    /// The model CLI's sessions, deleted before a key of their conversation is destroyed.
    pub sessions: &'a dyn ModelSessions,
    /// The lines' fold, holding the words opened so far, forgotten before their key is destroyed.
    pub opened: &'a Opened,
    /// Where a round draws the run that claims it, and whether another's is gone.
    pub runs: &'a dyn crate::secretary::run::Runs,
}

/// The conversations as a reader holds them: no field reaches a write of a line, a key or a
/// render.
#[derive(Clone, Copy)]
pub struct ReadConversations<'a> {
    /// Every line, its shape in the clear and its words locked.
    pub lines: &'a dyn Reads<LineEvent>,
    /// The key of every slot of words not erased, by name.
    pub keys: &'a dyn Gets<KeyName, TextKey>,
    pub opened: &'a Opened,
}

impl<'a> Conversations<'a> {
    #[must_use]
    pub fn reads(self) -> ReadConversations<'a> {
        ReadConversations {
            lines: self.lines,
            keys: self.keys,
            opened: self.opened,
        }
    }
}

impl ReadConversations<'_> {
    /// The key named `name`, or why its words are not here: a key the store does not hold, or
    /// cannot read, is missing.
    #[must_use]
    pub fn key(&self, name: &KeyName) -> Words<TextKey> {
        match self.keys.get(name) {
            Ok(Some(key)) => Words::kept(key),
            Ok(None) | Err(_) => Gone::Missing.into(),
        }
    }

    /// `read` of the lines' fold at the store's heads now.
    pub fn fold<T>(&self, read: impl FnOnce(&mut HeldLines<TheBox>) -> T) -> Result<T, StoreError> {
        crate::first_read::first("conversations", || {
            let graph = timed(Phase::Lines, || self.lines.graph())?;
            timed(Phase::Opened, || self.opened.read(&graph, self.keys, read))
        })
    }
}

/// Open a conversation with its first line; an empty `title` leaves it for `suzatary_topics::secretary::title::owed`.
///
/// # Errors
/// A name already taken.
pub fn start(
    conversations: Conversations<'_>,
    model: &dyn Model,
    id: &ConversationId,
    title: &str,
    kind: store::Kind,
    at: Datetime,
) -> Result<Stored, Refusal> {
    transcript::start(conversations, id, &opening(model, title, kind, at))?;
    read(conversations, id)
}

fn opening(model: &dyn Model, title: &str, kind: store::Kind, at: Datetime) -> Plain {
    Entry::Opened {
        at,
        title: Words::kept(title.to_owned()),
        model: model.name(),
        kind,
    }
}

/// Open [`DEFAULT`](suzatary_base::conversation_id::DEFAULT) unless a line already names it.
pub fn open_default(
    conversations: Conversations<'_>,
    model: &dyn Model,
    at: Datetime,
) -> Result<(), Refusal> {
    let default = &suzatary_base::conversation_id::DEFAULT;
    let opened = opening(model, "Secretary", store::Kind::Default, at);
    match transcript::start(conversations, default, &opened) {
        Err(StoreError::Taken { .. }) => Ok(()),
        started => started.map_err(Refusal::from),
    }
}

/// Begin a new conversation with its first line, its id that line's
/// ([`LineEvent::begun_id`](crate::secretary::line_event::LineEvent::begun_id)); an empty `title`
/// leaves it for `suzatary_topics::secretary::title::owed`.
///
/// # Errors
/// An id already taken.
pub fn begin(
    conversations: Conversations<'_>,
    model: &dyn Model,
    title: &str,
    kind: store::Kind,
    at: Datetime,
) -> Result<(ConversationId, Stored), Refusal> {
    let opened = Entry::Opened {
        at,
        title: Words::kept(title.to_owned()),
        model: model.name(),
        kind,
    };
    let id = transcript::begin(conversations, &opened)?;
    let stored = read(conversations, &id)?;
    Ok((id, stored))
}

/// One conversation, folded.
///
/// # Errors
/// [`Refusal::not_found`] for an unknown name, [`Refusal::internal`] for an unreadable file.
pub fn read(conversations: Conversations<'_>, id: &ConversationId) -> Result<Stored, Refusal> {
    Ok(transcript::read(conversations, id)?.stored().clone())
}

/// [`read`], opening [`DEFAULT`](suzatary_base::conversation_id::DEFAULT) the first time anything asks
/// for it, and no other id.
pub fn read_or_open_default(
    conversations: Conversations<'_>,
    model: &dyn Model,
    id: &ConversationId,
    at: Datetime,
) -> Result<Stored, Refusal> {
    if id.as_str() != suzatary_base::conversation_id::DEFAULT.as_str() {
        return read(conversations, id);
    }
    match read(conversations, id) {
        Err(refusal) if refusal.status() == Status::NotFound => {
            match start(
                conversations,
                model,
                id,
                "Secretary",
                store::Kind::Default,
                at,
            ) {
                Err(taken) if taken.status() == Status::Conflict => read(conversations, id),
                opened => opened,
            }
        }
        other => other,
    }
}

/// Every conversation, newest first, each folded to its heading fields.
pub fn list(conversations: Conversations<'_>) -> Result<Vec<Stored>, Refusal> {
    transcript::each(conversations)?
        .into_iter()
        .map(|(_, read)| {
            read.map(|read| read.stored().clone())
                .map_err(|failed| Refusal::internal(failed.to_string()))
        })
        .collect()
}

pub fn append(
    conversations: Conversations<'_>,
    id: &ConversationId,
    entry: &Plain,
) -> Result<(), Refusal> {
    transcript::push(conversations, id, entry)
        .map_err(|failed| Refusal::internal(failed.to_string()))
}
