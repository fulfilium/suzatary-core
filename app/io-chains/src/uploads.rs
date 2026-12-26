//! The uploads on disk as a post and an erasure reach them.

use suzatary_held::attachment::AttachmentId;
use suzatary_io_local::attachments::AttachmentStore;
use suzatary_io_local::blobs::Blobs;
use suzatary_lines::secretary::upload_store::{Upload, UploadStore};
use suzatary_store::store::{Doc as _, StoreError};

pub struct Uploads {
    pub sent: AttachmentStore,
    /// The files verbs hand the model; `upload_read` puts its copy of an upload among them.
    pub copies: Blobs,
}

impl UploadStore for Uploads {
    fn upload(&self, id: &AttachmentId) -> Result<Upload, StoreError> {
        Ok(match self.sent.uploaded(id)? {
            None => Upload::Absent,
            Some(_) if self.sent.is_sent(id)? => Upload::Sent,
            Some(uploaded) => Upload::Unsent { uploaded },
        })
    }

    fn sent(&self, id: &AttachmentId) -> Result<(), StoreError> {
        self.sent.sent(id)
    }

    fn remove(&self, id: &AttachmentId) -> Result<(), StoreError> {
        self.sent.remove(id)
    }

    fn copied(&self, id: &AttachmentId) -> Result<bool, StoreError> {
        Ok(self.copies.written(id)?.is_some())
    }

    fn remove_copy(&self, id: &AttachmentId) -> Result<(), StoreError> {
        self.copies.remove(id)
    }
}
