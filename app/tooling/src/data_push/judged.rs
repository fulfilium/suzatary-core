//! A copy of the index that the push judges before it commits.

use crate::Error;
use std::path::{Path, PathBuf};

/// The index copied beside itself. What is committed is exactly what was judged, since the server
/// writes objects meanwhile. The copy is removed when this drops, whether or not it became the
/// index.
pub(super) struct Judged {
    copy: PathBuf,
    index: PathBuf,
}

impl Judged {
    /// A copy of `index`, or none where git has not made one yet.
    pub(super) fn of(index: PathBuf) -> Result<Judged, Error> {
        let mut copy = index.clone().into_os_string();
        copy.push(".data-push");
        let copy = PathBuf::from(copy);
        let io = |source| Error::Io {
            path: copy.clone(),
            source,
        };
        match std::fs::copy(&index, &copy) {
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let _ = std::fs::remove_file(&copy);
            }
            Err(e) => return Err(io(e)),
        }
        Ok(Judged { copy, index })
    }

    pub(super) fn path(&self) -> &Path {
        &self.copy
    }

    /// The judged copy becomes the index.
    pub(super) fn adopt(&self) -> Result<(), Error> {
        std::fs::rename(&self.copy, &self.index).map_err(|source| Error::Io {
            path: self.index.clone(),
            source,
        })
    }
}

impl Drop for Judged {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.copy);
    }
}
