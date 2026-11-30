//! The pull request heads the maintainer admitted to the merge queue's live half:
//! `.git/train/queue-admitted`, one line `<commit> #<pr> <instant>` each, only ever appended to,
//! and only at a terminal.

use crate::Error;
use crate::admitted::Terminal;
use crate::instant::Instant;
use crate::oid::Oid;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The admitted head commits.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Entries(Vec<Oid>);

impl Entries {
    /// The file's commits; no file is none. A line that does not start with a full commit name is
    /// an error that names its file and line.
    pub(crate) fn read(path: &Path) -> Result<Entries, Error> {
        let text = match std::fs::read_to_string(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Entries(Vec::new())),
            Err(source) => {
                return Err(Error::Io {
                    path: path.to_owned(),
                    source,
                });
            }
            Ok(text) => text,
        };
        text.lines()
            .enumerate()
            .map(|(n, line)| {
                Oid::parse(line.split_once(' ').map_or(line, |(commit, _)| commit)).map_err(|why| {
                    Error::Unreadable {
                        path: path.to_owned(),
                        line: n + 1,
                        why: Box::new(why),
                    }
                })
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Entries)
    }

    #[must_use]
    pub(crate) fn admits(&self, commit: &Oid) -> bool {
        self.0.contains(commit)
    }

    /// `commit`, the head of pull request `pr`, admitted by a person at a terminal.
    pub(crate) fn admit(path: &Path, pr: u32, commit: &Oid, _: &Terminal) -> Result<(), Error> {
        let failed = |source| Error::Io {
            path: PathBuf::from(path),
            source,
        };
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .and_then(|mut file| {
                let line = format!("{commit} #{pr} {}\n", Instant::now());
                file.write_all(line.as_bytes())
            })
            .map_err(failed)
    }
}
