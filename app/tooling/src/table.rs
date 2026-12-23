//! The verdict table: `.git/train/gates/<gate>/live-full/<tree>`, one file of rows per tree, only
//! ever appended to.

use crate::data::Data;
use crate::gate::Gate;
use crate::oid::Oid;
use crate::{Error, Reading, Row};
use std::io::Write;
use std::path::{Path, PathBuf};

/// One gate's rows.
#[derive(Clone, Debug)]
pub struct Table {
    dir: PathBuf,
}

impl Table {
    /// The table of `gate` under `gates`, the repository's `.git/train/gates`.
    #[must_use]
    pub fn at(gates: &Path, gate: &Gate) -> Table {
        Table {
            dir: gates.join(gate.dir()).join("live-full"),
        }
    }

    /// What the rows of `tree` judged at `data` say together.
    pub fn read(&self, tree: &Oid, data: &Data) -> Result<Reading, Error> {
        let path = self.dir.join(tree.to_string());
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Reading::Unjudged),
            Err(source) => return Err(Error::Io { path, source }),
        };
        let rows = Row::parse_all(&text).map_err(|(line, why)| Error::Unreadable {
            path,
            line,
            why: Box::new(why),
        })?;
        Ok(Reading::of_rows(
            rows.iter().filter(|row| row.data == *data),
        ))
    }

    /// Appends one row, in one write, so a cut run leaves whole rows.
    pub fn write(&self, tree: &Oid, row: &Row) -> Result<(), Error> {
        let path = self.dir.join(tree.to_string());
        std::fs::create_dir_all(&self.dir)
            .and_then(|()| {
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&path)
            })
            .and_then(|mut file| file.write_all(format!("{row}\n").as_bytes()))
            .map_err(|source| Error::Io { path, source })
    }
}
