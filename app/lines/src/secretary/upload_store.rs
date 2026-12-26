//! The files the lines name, as a post and an erasure reach them.

use suzatary_base::capability::Datetime;
use suzatary_held::attachment::AttachmentId;
use suzatary_store::store::StoreError;

/// What the box holds of one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Upload {
    Absent,
    /// Last uploaded then, and not known to be named by a line since: a page may still send it.
    Unsent {
        uploaded: Datetime,
    },
    Sent,
}

/// The uploads on the box. Every writer of a file or of a mark holds the lines' lock, so a sweep
/// sees no upload half sent.
pub trait UploadStore: Sync {
    /// # Errors
    /// The store cannot be read.
    fn upload(&self, id: &AttachmentId) -> Result<Upload, StoreError>;

    /// Record that a line which names the file is about to be stored.
    ///
    /// # Errors
    /// The file may still read as [`Upload::Unsent`].
    fn sent(&self, id: &AttachmentId) -> Result<(), StoreError>;

    /// Remove the file and its private note; an absent file is removed already.
    ///
    /// # Errors
    /// Some of it may still be on disk.
    fn remove(&self, id: &AttachmentId) -> Result<(), StoreError>;

    /// Whether the box holds the model's copy: of an upload read to it, or of a file a verb made
    /// or opened.
    ///
    /// # Errors
    /// The store cannot be read.
    fn copied(&self, id: &AttachmentId) -> Result<bool, StoreError>;

    /// Remove the model's copy; an absent copy is removed already.
    ///
    /// # Errors
    /// The copy may still be on disk.
    fn remove_copy(&self, id: &AttachmentId) -> Result<(), StoreError>;
}
