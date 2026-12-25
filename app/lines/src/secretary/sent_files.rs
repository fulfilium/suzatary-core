//! Which files the lines name, and which an erasure takes with it.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::Hash;
use suzatary_conversations::secretary::tool_name::ToolName;
use suzatary_conversations::secretary::turn_shape::TurnShape;
use suzatary_conversations::secretary::verb_name::VerbName;
use suzatary_held::attachment::AttachmentId;
use suzatary_memory::secretary::locked_text::KeyName;
use suzatary_store::store::StoreError;

use crate::secretary::line_event::LineEvent;
use crate::secretary::line_shape::LineShape;
use crate::secretary::transcript::erased_lines;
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
    /// Named by a turn that no erasure names, wherever the turn is held.
    live: BTreeSet<&'l AttachmentId>,
    /// Each erased turn's files, by the turn's first key.
    erased: BTreeMap<&'l KeyName, BTreeSet<&'l AttachmentId>>,
    /// Filed for the model by a verb that did not read it from the uploads.
    filed: BTreeSet<&'l AttachmentId>,
    unread: &'l [Hash],
}

impl<'l> SentFiles<'l> {
    pub(crate) fn of(
        lines: impl IntoIterator<Item = (&'l Hash, &'l LineEvent)>,
        left_out: &'l LeftOut,
    ) -> Self {
        let lines: Vec<(&Hash, &LineEvent)> = lines.into_iter().collect();
        let erasures = erased_lines(lines.iter().copied());
        let mut files = SentFiles {
            live: BTreeSet::new(),
            erased: BTreeMap::new(),
            filed: BTreeSet::new(),
            unread: &left_out.unread,
        };
        for (_, line) in lines {
            match line.keys().next().filter(|key| erasures.contains_key(*key)) {
                Some(key) => files.erased.entry(key).or_default().extend(sent_by(line)),
                None => files.live.extend(sent_by(line)),
            }
            files.filed.extend(filed_by(line));
        }
        for line in &left_out.lines {
            files.live.extend(sent_by(line));
            files.filed.extend(filed_by(line));
        }
        files
    }

    /// Remove the files of the erased turn first sealed under `slot` that no live turn names and
    /// no page may still send. A slot that is not an erased turn has none.
    pub(crate) fn remove_with(
        &self,
        slot: &KeyName,
        uploads: &dyn UploadStore,
    ) -> Result<(), StoreError> {
        let erased = self.among(
            self.erased.get(slot).into_iter().flatten().copied(),
            &BTreeSet::new(),
            uploads,
        )?;
        self.remove(&erased.gone, uploads)
    }

    /// Every file still on the box whose every turn was erased. `sent` names files known to be sent
    /// though they have no mark.
    pub(crate) fn all(
        &self,
        sent: &BTreeSet<&AttachmentId>,
        uploads: &dyn UploadStore,
    ) -> Result<ErasedFiles<'l>, StoreError> {
        self.among(self.erased.values().flatten().copied(), sent, uploads)
    }

    fn among(
        &self,
        named: impl Iterator<Item = &'l AttachmentId>,
        sent: &BTreeSet<&AttachmentId>,
        uploads: &dyn UploadStore,
    ) -> Result<ErasedFiles<'l>, StoreError> {
        let mut files = ErasedFiles::default();
        for id in named.filter(|id| !self.live.contains(id)) {
            match uploads.upload(id)? {
                Upload::Absent => {}
                Upload::Unsent { .. } if !sent.contains(id) => {
                    files.waiting.insert(id);
                }
                Upload::Unsent { .. } | Upload::Sent => {
                    files.gone.insert(id);
                }
            }
        }
        match (files.gone.first(), self.unread) {
            // An object that does not read may be a message that still holds the file.
            (Some(id), [unread, ..]) => Err(StoreError::unwritable(
                "the files sent",
                format!("kept file {id}: object {unread} of the lines does not read"),
            )),
            (None, _) | (Some(_), []) => Ok(files),
        }
    }

    /// Remove each of `gone`, and the model's copy unless another verb filed the same bytes. The
    /// copy goes first, so a file whose copy stayed is still found by the next sweep.
    pub(crate) fn remove(
        &self,
        gone: &BTreeSet<&AttachmentId>,
        uploads: &dyn UploadStore,
    ) -> Result<(), StoreError> {
        gone.iter().try_for_each(|id| {
            if !self.filed.contains(id) {
                uploads.remove_copy(id)?;
            }
            uploads.remove(id)
        })
    }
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

/// The files a verb other than `upload_read` handed the model.
fn filed_by(line: &LineEvent) -> impl Iterator<Item = &AttachmentId> {
    let filed = if let LineShape::Said {
        turn: TurnShape::Tool { verb, files, .. },
        ..
    } = line.shape()
        && *verb != ToolName::Verb(VerbName::UploadRead)
    {
        files.as_slice()
    } else {
        &[]
    };
    filed.iter().map(|file| &file.id)
}
