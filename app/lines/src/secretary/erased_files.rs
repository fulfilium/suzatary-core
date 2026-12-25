//! The migration that removes the files of messages erased before an erasure removed files.

use std::collections::BTreeSet;

use suzatary_held::attachment::AttachmentId;
use suzatary_store::store::StoreError;

use crate::secretary::conversations::Conversations;
use crate::secretary::sent_files::SentFiles;
use crate::secretary::transcript::{left_out, lines_of};

/// What to do with the files once they are named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    Remove,
    Keep,
}

/// Hand `name_them` every file whose every message was erased, then do as it answers. A file that
/// no message ever named is not among them.
///
/// # Errors
/// A store that cannot be read, a file that may still be on disk, or an object of the lines that
/// does not read and so may hold one of the files. `name_them`'s own error removes nothing.
pub fn run(
    conversations: Conversations<'_>,
    name_them: impl FnOnce(&BTreeSet<&AttachmentId>) -> Result<Then, StoreError>,
) -> Result<(), StoreError> {
    let _held = conversations.lines.locked()?;
    let graph = conversations.lines.graph()?;
    let left_out = left_out(conversations.lines)?;
    let files = SentFiles::of(lines_of(graph.objects()), &left_out);
    let gone = files.all_gone(conversations.uploads)?;
    match name_them(&gone)? {
        Then::Remove => files.remove(&gone, conversations.uploads),
        Then::Keep => Ok(()),
    }
}
