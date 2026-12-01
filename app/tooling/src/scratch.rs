//! A directory of the tool's own for one run.

use crate::Error;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// A directory made empty and new under the system's temporary directory, removed when dropped.
#[derive(Debug)]
pub(crate) struct Scratch(PathBuf);

static MADE: AtomicU32 = AtomicU32::new(0);

impl Scratch {
    pub(crate) fn new() -> Result<Scratch, Error> {
        let path = std::env::temp_dir().join(format!(
            "train-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.subsec_nanos()),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path)
            .map(|()| Scratch(path.clone()))
            .map_err(|source| Error::Io { path, source })
    }

    #[must_use]
    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
impl Scratch {
    /// An executable file `name` holding `body`, written by a child process: a test that held
    /// the file open for writing would see `ETXTBSY` when another thread's `fork` copies the
    /// descriptor. The tool may depend on no workspace member, so this is not the testkit's.
    pub(crate) fn program(&self, name: &str, body: &str) -> PathBuf {
        use std::io::Write as _;
        use std::process::{Command, Stdio};
        let path = self.0.join(name);
        let mut child = Command::new("/bin/sh")
            .args(["-c", "cat >\"$1\" && chmod 755 \"$1\"", "sh"])
            .arg(&path)
            .stdin(Stdio::piped())
            .spawn()
            .expect("sh starts");
        child
            .stdin
            .take()
            .expect("a piped stdin")
            .write_all(body.as_bytes())
            .expect("the body reaches the child");
        assert!(child.wait().expect("the child ends").success());
        path
    }
}
