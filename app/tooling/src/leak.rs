//! Why the door refused a post to the public repository.

use crate::Error;
use crate::oid::Oid;
use crate::outbound::Post;
use crate::refusal::Refusal;
use crate::repo_path::RepoPath;
use std::fmt;
use std::num::NonZeroUsize;

/// A refusal of the door: what it found in an outbound of kind `F`, or that its guard said
/// nothing, which is never a pass. No refusal holds what the guard matched.
#[derive(Debug)]
pub(crate) enum Leak<F> {
    Found(F),
    Unchecked(CheckError),
}

/// What the door found in a public tree. Its hits are on stderr by `file:line`, never here: a
/// path can hold a term.
#[derive(Debug)]
pub(crate) enum TreeLeak {
    /// The guard read it whole and found something.
    Guard,
    /// The paths the push may not hold until a person admits them; each passed the guard.
    Held(Vec<RepoPath>),
}

/// Where the guard found something in a text. A text holds no file, path or admission, so no
/// other kind is made for it.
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

/// Why a leak guard said nothing of what it was to read.
#[derive(Debug)]
pub(crate) enum CheckError {
    /// It could not be written out, so the guard did not run.
    Unwritten { of: Of, why: String },
    /// The guard did not run whole (`public-tree.sh --check` exits 2, or a signal stopped it).
    Unrun { of: Of, status: String },
}

/// What a leak guard reads.
#[derive(Clone, Debug)]
pub(crate) enum Of {
    Tree(Oid),
    Text(Post),
}

impl Leak<TreeLeak> {
    /// What `train publishable` and `train push-gate` exit with: 1 a leak, 3 the check could not
    /// run (the status of every error of the tool, which no caller reads as a verdict), 4 held.
    #[must_use]
    pub(crate) fn status(&self) -> u8 {
        match self {
            Leak::Found(TreeLeak::Guard) => 1,
            Leak::Found(TreeLeak::Held(_)) => 4,
            Leak::Unchecked(_) => 3,
        }
    }

    /// A `--skip` is taken only on a tree the guard read whole and refused: a skipped commit is
    /// never deployed, so a tree that passes is published instead, and one the guard could not
    /// read is no reason to pass it over.
    pub(crate) fn skip<T>(verdict: Result<T, Leak<TreeLeak>>, skip: &Oid) -> Result<(), Error> {
        match verdict {
            Err(Leak::Found(TreeLeak::Guard)) => Ok(()),
            Ok(_) | Err(Leak::Found(TreeLeak::Held(_))) => {
                Err(Refusal::SkipPasses(skip.clone()).into())
            }
            Err(Leak::Unchecked(why)) => Err(Error::Unrun(format!("{why}. Nothing published."))),
        }
    }
}

impl<F: fmt::Display> fmt::Display for Leak<F> {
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

impl fmt::Display for Of {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Of::Tree(source) => write!(f, "the public tree of {}", source.short()),
            Of::Text(post) => write!(f, "{post}"),
        }
    }
}

impl fmt::Display for CheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CheckError::Unwritten { of, why } => {
                write!(
                    f,
                    "could not write {of}, so its leak guard did not run ({why})"
                )
            }
            CheckError::Unrun { of, status } => write!(
                f,
                "the leak guard could not run over {of} (it {status}; see above)"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CheckError, Leak, Of, TreeLeak};
    use crate::Error;
    use crate::oid::Oid;
    use crate::refusal::Refusal;

    /// `--skip` is taken only on a tree the guard read whole and refused: a clean tree is refused
    /// (it is published instead), as is one only held, and a check that could not run stops the
    /// publish as such.
    #[test]
    fn a_skip_is_never_taken_on_a_check_that_did_not_run() {
        let skip = Oid::parse(&format!("{:040x}", 7)).expect("an oid");
        assert!(Leak::skip(Err::<(), _>(Leak::Found(TreeLeak::Guard)), &skip).is_ok());
        for passes in [Ok(()), Err(Leak::Found(TreeLeak::Held(Vec::new())))] {
            let taken = Leak::skip(passes, &skip);
            assert!(
                matches!(taken, Err(Error::Refused(Refusal::SkipPasses(_)))),
                "{taken:?}"
            );
        }
        let unrun = Leak::<TreeLeak>::Unchecked(CheckError::Unrun {
            of: Of::Tree(skip.clone()),
            status: "exited 2".into(),
        });
        let unrun = Leak::skip(Err::<(), _>(unrun), &skip);
        assert!(
            matches!(&unrun, Err(e @ Error::Unrun(_)) if e.status() == 3),
            "{unrun:?}"
        );
    }
}
