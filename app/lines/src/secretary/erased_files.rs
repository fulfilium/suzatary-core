//! The migration that removes the files of messages erased before an erasure removed files.

use std::collections::{BTreeMap, BTreeSet};

use suzatary_base::capability::Datetime;
use suzatary_held::attachment::AttachmentId;
use suzatary_store::store::StoreError;

use crate::secretary::conversations::Conversations;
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
/// A file sent before the box marked files has no mark. A message written after the file's last
/// upload shows that it was sent; `Then::Remove` marks each such file, so a later erasure removes
/// it. The two times come from two clocks, so this is read here once and by no sweep.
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
    let mut last_sent: BTreeMap<&AttachmentId, Datetime> = BTreeMap::new();
    for line in lines_of(graph.objects())
        .map(|(_, line)| line)
        .chain(&left_out.lines)
    {
        for file in sent_by(line) {
            let last = last_sent.entry(file).or_insert(line.at());
            *last = line.at().max(*last);
        }
    }
    let mut sent = BTreeSet::new();
    for (file, at) in last_sent {
        match conversations.uploads.upload(file)? {
            Upload::Unsent { uploaded } if uploaded < at => {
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
