//! The program that reads what the box would post for leaks.

use crate::Error;
use crate::leak::CheckError;
use crate::outbound::Post;
use crate::public_tree::Script;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The leak guard: `public-tree.sh --check --strict`, which reads the deployment's lists, driving
/// the `suzatary` binary that matches. The binary is the deployed one, never one a tree it reads
/// built or chose, so a train cannot weaken the guard over itself.
#[derive(Clone, Debug)]
pub struct Matcher {
    bin: PathBuf,
    guard: PathBuf,
}

/// What the guard said of a directory it read whole.
pub(crate) enum Said {
    Clean,
    /// Its `file:line` hits.
    Found(Vec<String>),
}

impl Matcher {
    /// The app the box runs, as this checkout's `scripts/app-bin.sh --deployed` finds it, read
    /// through `script`'s guard.
    pub fn deployed(script: &Script) -> Result<Matcher, Error> {
        let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts");
        Ok(Matcher {
            bin: crate::deployed::app(&scripts)?,
            guard: script.path().to_owned(),
        })
    }

    #[cfg(any(test, feature = "seams"))]
    #[must_use]
    pub fn stub(bin: PathBuf, script: &Script) -> Matcher {
        Matcher {
            bin,
            guard: script.path().to_owned(),
        }
    }

    /// The guard over `dir`, every rule and none skipped (`--check --strict`), its hits kept, and
    /// printed on stderr after it ends. Its exit read: 0 clean, 1 found, anything else no verdict.
    pub(crate) fn kept(&self, dir: &Path, to: &Post) -> Result<Said, CheckError> {
        let mut cmd = Command::new(&self.guard);
        cmd.args(["--check", "--strict"])
            .arg(dir)
            .env("SUZATARY_BIN", &self.bin)
            .stderr(Stdio::inherit());
        let unrun = |status: String| {
            Err(CheckError::Unrun {
                to: to.clone(),
                status,
            })
        };
        let out = match cmd.output() {
            Ok(out) => out,
            Err(e) => return unrun(format!("did not start: {e}")),
        };
        let hits: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::to_owned)
            .collect();
        for hit in &hits {
            eprintln!("{hit}");
        }
        match out.status.code() {
            Some(0) => Ok(Said::Clean),
            Some(1) => Ok(Said::Found(hits)),
            Some(code) => unrun(format!("exited {code}")),
            None => unrun("was stopped by a signal".into()),
        }
    }
}
