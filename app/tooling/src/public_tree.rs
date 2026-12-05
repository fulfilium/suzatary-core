//! The leak guard's script.

use std::path::{Path, PathBuf};

/// `scripts/public-tree.sh`, which drives the leak guard.
#[derive(Clone, Debug)]
pub struct Script(PathBuf);

impl Script {
    /// The checkout's own.
    pub fn of_checkout() -> Result<Script, crate::Error> {
        Ok(Script(crate::git::top()?.join("scripts/public-tree.sh")))
    }

    #[cfg(any(test, feature = "seams"))]
    #[must_use]
    pub fn stub(path: PathBuf) -> Script {
        Script(path)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}
