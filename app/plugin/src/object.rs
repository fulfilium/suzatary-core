//! What a sink performs.

use suzatary_services::plugin::Digest;

/// The bytes the core printed, named by their digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Object {
    digest: Digest,
    bytes: Vec<u8>,
}

impl Object {
    #[must_use]
    pub fn new(bytes: Vec<u8>) -> Self {
        Self {
            digest: Digest::of(&bytes),
            bytes,
        }
    }

    #[must_use]
    pub(crate) fn digest(&self) -> Digest {
        self.digest
    }

    #[must_use]
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}
