//! Where a public store is pushed from: its git clone, the branch the clone follows on `origin`,
//! and the store's directory within that branch's tree.

use std::fmt;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use suzatary_io_access::run::{Cmd, succeed};

/// One public store's push, read from git where the store's directory stands. The roadmap is
/// the clone's own root on `master`; a project's store may be a directory of another branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pushed {
    /// The root of the git clone that holds the store.
    pub clone: PathBuf,
    /// The branch of `origin` the clone's current branch follows.
    pub branch: String,
    /// The store's directory within the branch's tree; `.` where the tree itself is the store.
    pub directory: PathBuf,
}

impl Pushed {
    /// The push of the store at `store`, a directory inside a clone whose branch has an upstream
    /// on `origin`.
    ///
    /// # Errors
    /// `store` is in no git clone, or its clone's branch follows no branch of `origin`.
    pub fn of(store: &Path) -> anyhow::Result<Self> {
        let ask = |args: &[&str]| -> anyhow::Result<String> {
            let ran = succeed(&Cmd::new("git").arg("-C").arg(store).args(args))
                .with_context(|| format!("asking git about the store {}", store.display()))?;
            Ok(ran.out().trim_end_matches('\n').to_owned())
        };
        let clone = PathBuf::from(ask(&["rev-parse", "--show-toplevel"])?);
        let prefix = ask(&["rev-parse", "--show-prefix"])?;
        let directory = match prefix.trim_end_matches('/') {
            "" => PathBuf::from("."),
            inside => PathBuf::from(inside),
        };
        let upstream = ask(&[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ])
        .with_context(|| format!("{} is on a branch that follows none", clone.display()))?;
        let Some(branch) = upstream.strip_prefix("origin/") else {
            bail!(
                "{} follows {upstream}, which is no branch of origin",
                clone.display()
            );
        };
        Ok(Self {
            clone,
            branch: branch.to_owned(),
            directory,
        })
    }
}

/// The line `suzatary instance public` prints and `train data-push` reads: the three fields,
/// tab-separated.
impl fmt::Display for Pushed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}\t{}\t{}",
            self.clone.display(),
            self.branch,
            self.directory.display()
        )
    }
}
