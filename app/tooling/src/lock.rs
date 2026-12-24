//! A file's lock, and the train's.

use crate::Error;
use crate::instant::Instant;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};

/// An `flock` held while this value lives. Std opens it close-on-exec, so no child keeps it.
/// The laws let this crate link no `suzatary_os::durable`, whose lock this would else be.
#[derive(Debug)]
pub(crate) struct Lock {
    _held: File,
}

impl Lock {
    /// `None` while another holds it.
    pub(crate) fn attempt(path: &Path) -> Result<Option<Self>, Error> {
        let file = open(path)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Self { _held: file })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(source)) => Err(io(path, source)),
        }
    }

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
