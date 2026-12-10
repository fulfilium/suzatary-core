//! The data repository, asked through git as a subprocess.

use super::entry::Entry;
use crate::{Error, process};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Whether the run may reach a remote. A dry run has no transport: a remote is neither read nor
/// written, whatever runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Transport {
    Open,
    Closed,
}

impl Transport {
    pub(super) fn apply(self, cmd: &mut Command) {
        match self {
            Transport::Open => {}
            Transport::Closed => {
                cmd.env("GIT_ALLOW_PROTOCOL", "none");
            }
        }
    }
}

pub(super) struct Tree {
    dir: PathBuf,
    transport: Transport,
    /// The copy of the index the next commands work in.
    index: Option<PathBuf>,
}

impl Tree {
    pub(super) fn new(dir: PathBuf, transport: Transport) -> Tree {
        Tree {
            dir,
            transport,
            index: None,
        }
    }

    /// The same repository, its index the file at `index`.
    pub(super) fn with_index(&self, index: &Path) -> Tree {
        Tree {
            dir: self.dir.clone(),
            transport: self.transport,
            index: Some(index.to_owned()),
        }
    }

    pub(super) fn git(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new("git");
        cmd.arg("-C").arg(&self.dir).args(args);
        self.transport.apply(&mut cmd);
        if let Some(index) = &self.index {
            cmd.env("GIT_INDEX_FILE", index);
        }
        cmd
    }

    pub(super) fn out(&self, args: &[&str]) -> Result<String, Error> {
        process::out(&mut self.git(args))
    }

    /// `git <args>`, which must succeed, its words shown.
    pub(super) fn act(&self, args: &[&str]) -> Result<(), Error> {
        if process::status(&mut self.git(args))?.success() {
            Ok(())
        } else {
            Err(Error::Run {
                command: format!("git {}", args.iter().take(1).copied().collect::<String>()),
                why: "it did not succeed".to_owned(),
            })
        }
    }

    /// Whether `git <args>` exits 0, its words shown.
    pub(super) fn holds(&self, args: &[&str]) -> Result<bool, Error> {
        process::status(&mut self.git(args)).map(|status| status.success())
    }

    /// The names of `git <args> -z`, a list of NUL-ended names.
    pub(super) fn names(&self, args: &[&str]) -> Result<Vec<String>, Error> {
        let text = process::out(&mut self.git(args))?;
        Ok(text
            .split('\0')
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect())
    }

    /// The pending changes under `paths`, every untracked file named.
    pub(super) fn status(&self, paths: &[String]) -> Result<Vec<Entry>, Error> {
        let mut args = vec![
            "status",
            "--porcelain=v1",
            "-z",
            "--no-renames",
            "--untracked-files=all",
        ];
        if !paths.is_empty() {
            args.push("--");
            args.extend(paths.iter().map(String::as_str));
        }
        Entry::parse_all(&process::out(&mut self.git(&args))?)
    }

    /// The bytes of the blob `spec` names.
    pub(super) fn blob(&self, spec: &str) -> Result<Vec<u8>, Error> {
        let mut cmd = self.git(&["cat-file", "blob", spec]);
        let out = process::output(&mut cmd)?;
        if out.status.success() {
            Ok(out.stdout)
        } else {
            Err(Error::Run {
                command: format!("git cat-file blob {spec}"),
                why: String::from_utf8_lossy(&out.stderr).trim().to_owned(),
            })
        }
    }

    pub(super) fn transport(&self) -> Transport {
        self.transport
    }

    /// `relative`, a path git named, in this repository.
    pub(super) fn path(&self, relative: &str) -> PathBuf {
        self.dir.join(relative)
    }
}
