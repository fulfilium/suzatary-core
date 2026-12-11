//! The record of what a sink has performed: one claim for each object of each plugin.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use suzatary_health::health::plugin::PluginName;
use suzatary_services::plugin::Digest;

/// What a claim found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    /// Nobody had claimed the object, and now the caller holds the claim.
    First,
    /// The object was claimed before, whether or not its requests all arrived.
    Already,
}

/// The ledger could not say whether the object was claimed, so nothing is sent.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the ledger of performed objects could not be written: {0}")]
pub struct LedgerError(String);

/// Where a claim is kept. A claim is never given back: an object whose requests are half sent is
/// not sent again, because the host cannot tell which half arrived.
pub trait Ledger {
    /// Claim `object` for `plugin`: [`Claim::First`] for exactly one caller, however many ask,
    /// and [`Claim::Already`] for every other.
    ///
    /// # Errors
    /// [`LedgerError`] when the claim cannot be recorded.
    fn claim(&self, plugin: &PluginName, object: Digest) -> Result<Claim, LedgerError>;
}

/// A ledger in a directory: one file for each claim, made by the one call that creates it, so two
/// processes that claim one object cannot both win.
#[derive(Debug, Clone)]
pub struct Dir(PathBuf);

impl Dir {
    #[must_use]
    pub fn new(dir: PathBuf) -> Self {
        Self(dir)
    }
}

impl Ledger for Dir {
    fn claim(&self, plugin: &PluginName, object: Digest) -> Result<Claim, LedgerError> {
        let failed = |error: std::io::Error| LedgerError(error.to_string());
        fs::create_dir_all(&self.0).map_err(failed)?;
        let file = self.0.join(format!("{plugin}-{object}"));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(file)
        {
            Ok(_) => Ok(Claim::First),
            Err(taken) if taken.kind() == ErrorKind::AlreadyExists => Ok(Claim::Already),
            Err(error) => Err(failed(error)),
        }
    }
}

#[cfg(test)]
pub(crate) use memory::Memory;

#[cfg(test)]
mod memory {
    use std::collections::HashSet;
    use std::sync::{Mutex, PoisonError};

    use super::{Claim, Digest, Ledger, LedgerError, PluginName};

    /// A ledger of one process, for the tests.
    #[derive(Debug, Default)]
    pub(crate) struct Memory(Mutex<HashSet<(PluginName, Digest)>>);

    impl Ledger for Memory {
        fn claim(&self, plugin: &PluginName, object: Digest) -> Result<Claim, LedgerError> {
            let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            Ok(if held.insert((plugin.clone(), object)) {
                Claim::First
            } else {
                Claim::Already
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two processes that claim one object share the directory: the first wins, the second finds
    /// the file the first made, and another plugin's claim of the same object is its own.
    #[test]
    fn a_claim_in_a_directory_is_first_once_across_ledgers() {
        let dir = suzatary_testkit::scratch("ledger");
        let claims = dir.path().join("sinks");
        let (first, second) = (Dir::new(claims.clone()), Dir::new(claims));
        let ntfy = PluginName::parse("ntfy").expect("a name");
        let object = Digest::of(b"a push");
        assert_eq!(first.claim(&ntfy, object), Ok(Claim::First));
        assert_eq!(second.claim(&ntfy, object), Ok(Claim::Already));
        let fcm = PluginName::parse("fcm").expect("a name");
        assert_eq!(second.claim(&fcm, object), Ok(Claim::First));
    }
}
