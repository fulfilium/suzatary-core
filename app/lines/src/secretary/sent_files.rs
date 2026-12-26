//! Which files the lines name, and which an erasure takes with it.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::{Envelope, Hash, parents_of};
use suzatary_conversations::secretary::tool_name::ToolName;
use suzatary_conversations::secretary::turn_shape::TurnShape;
use suzatary_conversations::secretary::verb_name::VerbName;
use suzatary_held::attachment::AttachmentId;
use suzatary_store::store::StoreError;

use crate::secretary::line_event::LineEvent;
use crate::secretary::line_shape::LineShape;
use crate::secretary::step::Step;
use crate::secretary::transcript::{Named, erased_lines, lines_of};
use crate::secretary::upload_store::{Upload, UploadStore};

/// The lines a store holds outside its history, for a cause that can be mended.
#[derive(Debug, Default)]
pub(crate) struct LeftOut {
    pub(crate) lines: Vec<LineEvent>,
    /// The objects that do not read as a line at all.
    pub(crate) unread: Vec<Hash>,
}

/// The files on the box whose every message was erased.
#[derive(Debug, Default)]
pub struct ErasedFiles<'l> {
    pub gone: BTreeSet<&'l AttachmentId>,
    /// Not known to be sent since the last upload, so a page may still send each: they stay.
    pub waiting: BTreeSet<&'l AttachmentId>,
}

/// The files a store's lines name, read from the lines' clear shapes alone.
#[derive(Debug)]
pub(crate) struct SentFiles<'l> {
    /// Named by a turn that stands, wherever its line is held.
    live: BTreeSet<&'l AttachmentId>,
    /// Named by an erased turn: a line an erasure names, or a lookup made for erased answers alone.
    erased: BTreeSet<&'l AttachmentId>,
    unread: &'l [Hash],
}

impl<'l> SentFiles<'l> {
    pub(crate) fn of(
        objects: impl IntoIterator<Item = impl Named<'l>>,
        left_out: &'l LeftOut,
    ) -> Self {
        let objects: BTreeMap<&Hash, &Envelope<LineEvent>> =
            objects.into_iter().map(Named::named).collect();
        let lines: Vec<(&Hash, &LineEvent)> =
            lines_of(objects.iter().map(|(&name, &object)| (name, object))).collect();
        let erasures = erased_lines(lines.iter().copied());
        let erased = |line: &LineEvent| {
            line.keys()
                .next()
                .is_some_and(|key| erasures.contains_key(key))
        };
        let gone_with_answers = lookups_of_erased_answers(&objects, &erased);
        let mut files = SentFiles {
            live: BTreeSet::new(),
            erased: BTreeSet::new(),
            unread: &left_out.unread,
        };
        for (name, line) in lines {
            let named = if erased(line) || gone_with_answers.contains(name) {
                &mut files.erased
            } else {
                &mut files.live
            };
            named.extend(named_by(line));
        }
        for line in &left_out.lines {
            files.live.extend(named_by(line));
        }
        files
    }

    /// Every file still on the box whose every turn was erased. `sent` names files known to be sent
    /// though they have no mark.
    ///
    /// # Errors
    /// The uploads cannot be read, or an object of the lines does not read and so may be a message
    /// that still holds one of the files.
    pub(crate) fn erased(
        &self,
        sent: &BTreeSet<&AttachmentId>,
        uploads: &dyn UploadStore,
    ) -> Result<ErasedFiles<'l>, StoreError> {
        let mut files = ErasedFiles::default();
        for id in self.erased.difference(&self.live) {
            match uploads.upload(id)? {
                Upload::Absent => {
                    if uploads.copied(id)? {
                        files.gone.insert(id);
                    }
                }
                Upload::Unsent { .. } if !sent.contains(id) => {
                    files.waiting.insert(id);
                }
                Upload::Unsent { .. } | Upload::Sent => {
                    files.gone.insert(id);
                }
            }
        }
        match (files.gone.first(), self.unread) {
            (Some(id), [unread, ..]) => Err(StoreError::unwritable(
                "the files sent",
                format!("kept file {id}: object {unread} of the lines does not read"),
            )),
            (None, _) | (Some(_), []) => Ok(files),
        }
    }

    /// Remove each of `gone` and the model's copy of it. The copy goes first, so an upload and
    /// its mark stay while the copy does.
    ///
    /// # Errors
    /// Names every file that may still be on disk; the others are gone.
    pub(crate) fn remove(
        gone: &BTreeSet<&AttachmentId>,
        uploads: &dyn UploadStore,
    ) -> Result<(), StoreError> {
        let removed = |id: &AttachmentId| {
            uploads.remove_copy(id)?;
            uploads.remove(id)
        };
        let kept: Vec<String> = gone
            .iter()
            .filter_map(|id| removed(id).err().map(|failed| format!("{id}: {failed}")))
            .collect();
        if kept.is_empty() {
            Ok(())
        } else {
            Err(StoreError::unwritable("the files sent", kept.join("; ")))
        }
    }
}

/// The lookups that filed for erased answers and for no standing one. A file is shown to a person
/// by the answer it was made for, and an erasure of that answer names the answer's line alone, so
/// the answer's turn takes in each lookup back to where the box began it.
fn lookups_of_erased_answers<'l>(
    objects: &BTreeMap<&'l Hash, &'l Envelope<LineEvent>>,
    erased: &dyn Fn(&LineEvent) -> bool,
) -> BTreeSet<&'l Hash> {
    let mut of_erased = BTreeSet::new();
    let mut of_standing = BTreeSet::new();
    for object in objects.values() {
        let Some(answer) = object.event() else {
            continue;
        };
        if Step::of(answer.shape()) != Step::Answers {
            continue;
        }
        let claimed = if erased(answer) {
            &mut of_erased
        } else {
            &mut of_standing
        };
        let mut back = parents_of(object);
        let mut seen = BTreeSet::new();
        while let Some(name) = back.pop() {
            let Some((&name, &object)) = objects.get_key_value(&name) else {
                continue;
            };
            if !seen.insert(name) {
                continue;
            }
            let Some(line) = object.event() else {
                back.extend(parents_of(object));
                continue;
            };
            if Step::of(line.shape()).bounds_an_answer() {
                continue;
            }
            if filed_by(line).next().is_some() {
                claimed.insert(name);
            }
            back.extend(parents_of(object));
        }
    }
    &of_erased - &of_standing
}

/// The files a person's message was sent with.
pub fn sent_by(line: &LineEvent) -> impl Iterator<Item = &AttachmentId> {
    let sent = match line.shape() {
        LineShape::Said {
            turn: TurnShape::Person { attachments, .. },
            ..
        } => attachments.as_slice(),
        LineShape::Said {
            turn: TurnShape::Model { .. } | TurnShape::Tool { .. } | TurnShape::Act { .. },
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
        | LineShape::Began { .. }
        | LineShape::Again { .. } => &[],
    };
    sent.iter().map(|attachment| &attachment.id)
}

/// The files a verb other than `upload_read` handed the model: made, or opened from where one can
/// be made again. `upload_read` reads a file a message was sent with, which that message names.
fn filed_by(line: &LineEvent) -> impl Iterator<Item = &AttachmentId> {
    let filed = match line.shape() {
        LineShape::Said {
            turn: TurnShape::Tool { verb, files, .. },
            ..
        } if *verb != ToolName::Verb(VerbName::UploadRead) => files.as_slice(),
        LineShape::Said {
            turn:
                TurnShape::Tool { .. }
                | TurnShape::Person { .. }
                | TurnShape::Model { .. }
                | TurnShape::Act { .. },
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
        | LineShape::Began { .. }
        | LineShape::Again { .. } => &[],
    };
    filed.iter().map(|file| &file.id)
}

/// The files a line names: each stays while a line that names it stands.
pub fn named_by(line: &LineEvent) -> impl Iterator<Item = &AttachmentId> {
    sent_by(line).chain(filed_by(line))
}
