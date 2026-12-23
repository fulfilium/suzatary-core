//! One line of the verdict table.

use crate::data::Data;
use crate::instant::Instant;
use crate::oid::Oid;
use crate::{Error, Outcome};
use std::fmt;

/// One judged run of the live half: `<ok|failed> <commit> <instant> data:<digest>`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Row {
    pub outcome: Outcome,
    /// The commit gated; its tree is the row's file.
    pub commit: Oid,
    pub at: Instant,
    /// The owner's stores as they stood when the run began.
    pub data: Data,
}

impl Row {
    pub fn parse(line: &str) -> Result<Row, Error> {
        if let [outcome, commit, at, data] = line.split(' ').collect::<Vec<_>>()[..]
            && let Some(digest) = data.strip_prefix("data:")
        {
            return Ok(Row {
                outcome: Outcome::parse(outcome)?,
                commit: Oid::parse(commit)?,
                at: Instant::parse(at)?,
                data: Data::parse(digest)?,
            });
        }
        Err(Error::Malformed(format!(
            "\"{line}\" is not <ok|failed> <commit> <instant> data:<digest>"
        )))
    }

    /// A file's rows, each ending in a newline; the error names the line, counted from 1.
    pub fn parse_all(text: &str) -> Result<Vec<Row>, (usize, Error)> {
        let mut lines: Vec<&str> = text.split('\n').collect();
        if lines.pop() != Some("") {
            return Err((
                lines.len() + 1,
                Error::Malformed("the last line has no newline".into()),
            ));
        }
        lines
            .into_iter()
            .enumerate()
            .map(|(at, line)| Row::parse(line).map_err(|e| (at + 1, e)))
            .collect()
    }
}

impl fmt::Display for Row {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let outcome = self.outcome.word();
        write!(
            f,
            "{outcome} {} {} data:{}",
            self.commit, self.at, self.data
        )
    }
}
