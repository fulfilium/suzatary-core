//! A coding session's report, as its branch carries it.

use serde::{Deserialize, Serialize};

use suzatary_base::repo_ids::RepoPath;

/// The most of a report a card carries, in bytes; the rest is cut and says so.
pub(crate) const MAX_REPORT_BYTES: usize = 64 * 1024;

/// How many lines one file of a branch changed, as `git diff --numstat` says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Lines {
    Text {
        /// Lines added.
        added: u32,
        removed: u32,
    },
    Binary,
}

/// One file of a branch's diff against the default branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileStat {
    pub path: RepoPath,
    pub lines: Lines,
}

/// A session's report: its branch's commit messages and its diff stat. The session's own
/// account of its work is its pull request's description, which the box does not read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// The branch's commits, oldest first.
    pub text: String,
    pub stat: Vec<FileStat>,
}

impl Report {
    /// A report, its text cut to `MAX_REPORT_BYTES` at a character boundary with a line saying
    /// where.
    #[must_use]
    pub fn new(text: &str, stat: Vec<FileStat>) -> Self {
        let text = if text.len() <= MAX_REPORT_BYTES {
            text.to_owned()
        } else {
            let end = (0..=MAX_REPORT_BYTES)
                .rev()
                .find(|at| text.is_char_boundary(*at))
                .unwrap_or_default();
            format!(
                "{}\n\n[cut: the report is {} bytes; the rest is on the branch]",
                &text[..end],
                text.len()
            )
        };
        Self { text, stat }
    }
}
