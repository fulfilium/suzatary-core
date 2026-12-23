//! A lock on a file, and the train's: one train at a time in a checkout. The laws let this crate
//! link no member of the workspace, so the lock is its own and not `suzatary_os::durable`'s.

use crate::Error;
use crate::instant::Instant;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};

/// An `flock` on a file, held while this value lives. Its descriptor is the `File`'s own, which
/// std opens close-on-exec and nothing here hands to a command, so no child holds the lock: it is
/// free the moment this process ends, whatever the children left running.
#[derive(Debug)]
pub(crate) struct Lock {
    _held: File,
}

impl Lock {
    /// The lock on `path`, created empty when absent, or `None` while another holds it.
    pub(crate) fn attempt(path: &Path) -> Result<Option<Self>, Error> {
        let file = open(path)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Self { _held: file })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(source)) => Err(io(path, source)),
        }
    }

    /// The lock on `path` once no other holds it.
    pub(crate) fn wait(path: &Path) -> Result<Self, Error> {
        let file = open(path)?;
        file.lock().map_err(|source| io(path, source))?;
        Ok(Self { _held: file })
    }
}

fn open(path: &Path) -> Result<File, Error> {
    File::options()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|source| io(path, source))
}

fn io(path: &Path, source: std::io::Error) -> Error {
    Error::Io {
        path: path.to_owned(),
        source,
    }
}

/// The train's state directory and the verb that takes its lock, for `lock.holder`.
pub(crate) struct Holder<'a> {
    pub state: &'a Path,
    pub verb: &'a str,
}

impl Holder<'_> {
    /// The lock, or the words of the train that holds it.
    pub(crate) fn take(&self) -> Result<Lock, Error> {
        match Lock::attempt(&self.path()?)? {
            Some(lock) => self.held(lock),
            None => Err(Error::Busy(
                std::fs::read_to_string(self.state.join("lock.holder"))
                    .unwrap_or_default()
                    .trim()
                    .to_owned(),
            )),
        }
    }

    /// The lock once the train that holds it lets it go.
    pub(crate) fn wait(&self) -> Result<Lock, Error> {
        self.held(Lock::wait(&self.path()?)?)
    }

    fn held(&self, lock: Lock) -> Result<Lock, Error> {
        let holder = self.state.join("lock.holder");
        let line = format!(
            "{}, pid {}, since {}\n",
            self.verb,
            std::process::id(),
            Instant::now()
        );
        std::fs::write(&holder, line).map_err(|source| io(&holder, source))?;
        Ok(lock)
    }

    /// The lock's file, in a state directory that exists.
    fn path(&self) -> Result<PathBuf, Error> {
        std::fs::create_dir_all(self.state).map_err(|source| io(self.state, source))?;
        Ok(self.state.join("lock"))
    }
}
