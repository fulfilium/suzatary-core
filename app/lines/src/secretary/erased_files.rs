//! The migration that removes the files of messages erased before an erasure removed files.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::{Envelope, Hash, parents_of};
use suzatary_base::capability::Datetime;
use suzatary_conversations::secretary::turn_shape::TurnShape;
use suzatary_held::attachment::AttachmentId;
use suzatary_store::store::StoreError;

use crate::secretary::conversations::Conversations;
use crate::secretary::line_event::LineEvent;
use crate::secretary::line_shape::LineShape;
use crate::secretary::sent_files::{ErasedFiles, SentFiles, sent_by};
use crate::secretary::transcript::{left_out, lines_of};
use crate::secretary::upload_store::Upload;

/// What to do with the files once they are named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    Remove,
    Keep,
}

/// Hand `name_them` every file whose every message was erased, then do as it answers. A file that
/// no message ever named is not among them.
///
/// A file sent before the box marked files has no mark. `Then::Remove` marks each that was last
/// uploaded before a message with it was written and before the box answered that message, so a
/// later erasure removes it. The message's time is a claim of the device that wrote it, and a clock
/// that runs ahead would count a file picked again after the message as sent; the answer's time is
/// the box's own. Times are read here once and by no sweep.
///
/// # Errors
/// A store that cannot be read, a file that may still be on disk, or an object of the lines that
/// does not read and so may hold one of the files. `name_them`'s own error removes nothing.
pub fn run(
    conversations: Conversations<'_>,
    name_them: impl FnOnce(&ErasedFiles<'_>) -> Result<Then, StoreError>,
) -> Result<(), StoreError> {
    let _held = conversations.lines.locked()?;
    let graph = conversations.lines.graph()?;
    let left_out = left_out(conversations.lines)?;
    let files = SentFiles::of(lines_of(graph.objects()), &left_out);
    let answered = first_answers(graph.objects());
    let mut last_taken: BTreeMap<&AttachmentId, Datetime> = BTreeMap::new();
    for (name, line) in lines_of(graph.objects()) {
        let Some(answered) = answered.get(name) else {
            continue;
        };
        let taken = line.at().min(*answered);
        for file in sent_by(line) {
            let last = last_taken.entry(file).or_insert(taken);
            *last = taken.max(*last);
        }
    }
    let mut sent = BTreeSet::new();
    for (file, taken) in last_taken {
        match conversations.uploads.upload(file)? {
            Upload::Unsent { uploaded } if uploaded < taken => {
                sent.insert(file);
            }
            Upload::Unsent { .. } | Upload::Sent | Upload::Absent => {}
        }
    }
    let erased = files.erased(&sent, conversations.uploads)?;
    match name_them(&erased)? {
        Then::Remove => {
            for file in &sent {
                conversations.uploads.sent(file)?;
            }
            files.remove(&erased.gone, conversations.uploads)
        }
        Then::Keep => Ok(()),
    }
}

/// When the box first answered each line, by the box's clock.
fn first_answers<'l>(
    objects: impl Iterator<Item = (&'l Hash, &'l Envelope<LineEvent>)>,
) -> BTreeMap<Hash, Datetime> {
    let mut first = BTreeMap::new();
    for (_, object) in objects {
        let Some(line) = object.event() else { continue };
        for answered in answered_by(object, line) {
            let at = first.entry(answered).or_insert(line.at());
            *at = line.at().min(*at);
        }
    }
    first
}

/// The lines that `line` is the box's answer to.
fn answered_by(object: &Envelope<LineEvent>, line: &LineEvent) -> Vec<Hash> {
    match line.shape() {
        LineShape::Began { covers, .. } => covers.iter().map(|covered| covered.line).collect(),
        LineShape::Said {
            turn: TurnShape::Model { .. } | TurnShape::Tool { .. },
            ..
        } => parents_of(object),
        LineShape::Said {
            turn: TurnShape::Person { .. } | TurnShape::Act { .. },
            ..
        }
        | LineShape::Opened { .. }
        | LineShape::SetUp { .. }
        | LineShape::Titled { .. }
        | LineShape::Proposed { .. }
        | LineShape::Reviewed { .. }
        | LineShape::ReviewFailed { .. }
        | LineShape::Stopped { .. }
        | LineShape::Rewound { .. }
        | LineShape::Scoped { .. }
        | LineShape::Coding { .. }
        | LineShape::Erased { .. }
        | LineShape::Resealed { .. }
        | LineShape::Again { .. } => Vec::new(),
    }
}
