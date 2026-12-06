//! Why the door refused a post to the public repository.

use crate::outbound::Post;
use std::fmt;
use std::num::NonZeroUsize;

/// A refusal of the door: what it found in a text, or that its guard said nothing, which is never
/// a pass. No refusal holds what the guard matched.
#[derive(Debug)]
pub(crate) enum Leak {
    Found(InText),
    Unchecked(CheckError),
}

/// Where the guard found something in a text. Its hits are on stderr by `file:line`, never here.
#[derive(Debug)]
pub(crate) struct InText {
    pub(crate) to: Post,
    pub(crate) lines: Vec<Line>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Line {
    /// The text as a whole: the guard cannot read it as words, or named no line of it.
    Whole,
    At(NonZeroUsize),
}

/// Why a leak guard said nothing of the text it was to read.
#[derive(Debug)]
pub(crate) enum CheckError {
    /// It could not be written out, so the guard did not run.
    Unwritten { to: Post, why: String },
    /// The guard did not run whole (`public-tree.sh --check` exits 2, or a signal stopped it).
    Unrun { to: Post, status: String },
}

impl fmt::Display for Leak {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Leak::Found(found) => write!(f, "{found}"),
            Leak::Unchecked(why) => write!(f, "{why}"),
        }
    }
}

impl fmt::Display for InText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let at: Vec<String> = self
            .lines
            .iter()
            .map(|line| match line {
                Line::Whole => "the whole text".to_owned(),
                Line::At(n) => format!("line {n}"),
            })
            .collect();
        write!(
            f,
            "{} did not pass its leak guard at {}, so it is not posted; a text is never admitted: \
             write it as words",
            self.to,
            at.join(", ")
        )
    }
}

impl fmt::Display for CheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CheckError::Unwritten { to, why } => {
                write!(
                    f,
                    "could not write {to}, so its leak guard did not run ({why})"
                )
            }
            CheckError::Unrun { to, status } => write!(
                f,
                "the leak guard could not run over {to} (it {status}; see above)"
            ),
        }
    }
}
