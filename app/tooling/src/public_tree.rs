//! A commit's public tree, written out.

use crate::Error;
use crate::leak::{CheckError, Of};
use crate::oid::Oid;
use crate::repo_path::RepoPath;
use crate::scratch::Scratch;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// `scripts/public-tree.sh`, which writes a commit's public tree and drives the leak guard.
#[derive(Clone, Debug)]
pub struct Script(PathBuf);

/// The public tree of a commit, written out: read here, and pushed only once the door passes it
/// (`outbound::Tree`).
#[derive(Debug)]
pub(crate) struct Written {
    scratch: Scratch,
    source: Oid,
}

impl Script {
    /// The checkout's own.
    pub fn of_checkout() -> Result<Script, Error> {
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

    /// `source`'s public tree, written out; its words go to stderr.
    pub(crate) fn write(&self, source: &Oid) -> Result<Written, CheckError> {
        let unwritten = |why: String| CheckError::Unwritten {
            of: Of::Tree(source.clone()),
            why,
        };
        let scratch = Scratch::new().map_err(|e| unwritten(e.to_string()))?;
        let status = Command::new(&self.0)
            .arg(scratch.path().join("tree"))
            .arg(source.to_string())
            .stdout(Stdio::null())
            .status()
            .map_err(|e| unwritten(e.to_string()))?;
        if status.success() {
            Ok(Written {
                scratch,
                source: source.clone(),
            })
        } else {
            Err(unwritten(format!("{} {status}", self.0.display())))
        }
    }
}

impl Written {
    #[must_use]
    pub(crate) fn source(&self) -> &Oid {
        &self.source
    }

    #[must_use]
    pub(crate) fn dir(&self) -> PathBuf {
        self.scratch.path().join("tree")
    }

    /// Every file's path, as `find -type f` lists them.
    pub(crate) fn paths(&self) -> Result<Vec<RepoPath>, Error> {
        let mut paths = Vec::new();
        files(&self.dir(), "", &mut paths)?;
        Ok(paths)
    }
}

fn files(dir: &Path, prefix: &str, into: &mut Vec<RepoPath>) -> Result<(), Error> {
    let io = |source| Error::Io {
        path: dir.to_owned(),
        source,
    };
    for entry in std::fs::read_dir(dir).map_err(io)? {
        let entry = entry.map_err(io)?;
        let name = entry.file_name().into_string().map_err(|name| {
            Error::Malformed(format!(
                "{} under {} is not UTF-8",
                name.display(),
                dir.display()
            ))
        })?;
        let path = format!("{prefix}{name}");
        let kind = entry.file_type().map_err(io)?;
        if kind.is_dir() {
            files(&entry.path(), &format!("{path}/"), into)?;
        } else if kind.is_file() {
            into.push(RepoPath::parse(&path)?);
        }
    }
    Ok(())
}
