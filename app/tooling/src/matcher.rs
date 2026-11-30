//! The program that reads what the box would publish for leaks.

use crate::Error;
use crate::admission::{Admission, Vouch};
use crate::leak::{CheckError, Of};
use crate::public_tree::Script;
use crate::repo_path::RepoPath;
use crate::{git, process};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

/// The admitted files, the findings `.gitleaksignore` vouches for, and the secret rules, each at
/// its path in a public tree.
pub const MANIFEST: &str = "scripts/public-admitted.sha256";
pub const IGNORE: &str = ".gitleaksignore";
pub const RULES: &str = "scripts/secret-rules.toml";
pub const ADMISSION_FILES: [&str; 3] = [MANIFEST, IGNORE, RULES];

/// The leak guard: `public-tree.sh --check --strict`, which reads the deployment's lists, driving
/// the `suzatary` binary that matches. The binary is the deployed one, never one a tree it reads
/// built or chose, so a train cannot weaken the guard over itself.
#[derive(Clone, Debug)]
pub struct Matcher {
    bin: PathBuf,
    guard: PathBuf,
}

/// What the guard said of a directory it read whole.
pub(crate) enum Said<H> {
    Clean,
    /// Its `file:line` hits: `()` where they went to stderr as it found them.
    Found(H),
}

impl Matcher {
    /// The app the box runs, as this checkout's `scripts/app-bin.sh --deployed` finds it, read
    /// through `script`'s guard.
    pub fn deployed(script: &Script) -> Result<Matcher, Error> {
        let app_bin = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/app-bin.sh");
        let out = Command::new(app_bin)
            .arg("--deployed")
            .stderr(Stdio::inherit())
            .output()
            .map_err(|e| Error::Unrun(format!("{app_bin} did not run: {e}")))?;
        let dir = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if !out.status.success() || dir.is_empty() {
            return Err(Error::Unrun(
                "there is no deployed app to read the tree with (scripts/deploy.sh <rev> first)"
                    .into(),
            ));
        }
        Ok(Matcher {
            bin: Path::new(&dir).join("bin/suzatary"),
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

    /// The guard over `dir`, every rule and none skipped (`--check --strict`), its hits printed on
    /// stderr as it finds them.
    pub(crate) fn shown(&self, dir: &Path, of: &Of) -> Result<Said<()>, CheckError> {
        let status = self.check(dir).stdout(std::io::stderr()).status();
        said(of, status, || ())
    }

    /// The guard over `dir`, its hits kept, and printed on stderr after it ends.
    pub(crate) fn kept(&self, dir: &Path, of: &Of) -> Result<Said<Vec<String>>, CheckError> {
        let out = self.check(dir).stderr(Stdio::inherit()).output();
        let (status, hits) = match out {
            Ok(out) => {
                let hits: Vec<String> = String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .map(str::to_owned)
                    .collect();
                for hit in &hits {
                    eprintln!("{hit}");
                }
                (Ok(out.status), hits)
            }
            Err(e) => (Err(e), Vec::new()),
        };
        said(of, status, || hits)
    }

    fn check(&self, dir: &Path) -> Command {
        let mut cmd = Command::new(&self.guard);
        cmd.args(["--check", "--strict"])
            .arg(dir)
            .env("SUZATARY_BIN", &self.bin);
        cmd
    }

    /// What the admission files under `dir` vouch for; a file absent vouches for nothing.
    pub(crate) fn admissions(&self, dir: &Path) -> Result<BTreeSet<Admission>, Error> {
        let present = |name: &str| {
            let path = dir.join(name);
            path.is_file().then_some(path)
        };
        let null = || PathBuf::from("/dev/null");
        let mut leaks = Command::new(&self.bin);
        leaks
            .args(["leaks", "--terms", "/dev/null", "--words", "/dev/null"])
            .args(["--links", "/dev/null", "--admissions", "--admitted"])
            .arg(present(MANIFEST).unwrap_or_else(null))
            .arg("--findings")
            .arg(present(IGNORE).unwrap_or_else(null))
            .stderr(Stdio::inherit());
        let mut admissions = process::out(&mut leaks)
            .map_err(|e| Error::Unrun(format!("the matcher read no admissions: {e}")))?
            .lines()
            .map(Admission::parse)
            .collect::<Result<BTreeSet<_>, _>>()?;
        if let Some(rules) = present(RULES) {
            // A change to the secret rules changes what passes, so their bytes are admitted as a
            // line is.
            let blob = git::hash_object(&rules)?;
            admissions.insert(Admission {
                path: RepoPath::parse(RULES)?,
                vouch: Vouch::Rules(blob.to_string()),
            });
        }
        Ok(admissions)
    }
}

/// The guard's exit read: 0 clean, 1 found, anything else no verdict.
fn said<H>(
    of: &Of,
    status: std::io::Result<ExitStatus>,
    hits: impl FnOnce() -> H,
) -> Result<Said<H>, CheckError> {
    let unrun = |status: String| {
        Err(CheckError::Unrun {
            of: of.clone(),
            status,
        })
    };
    match status.map(|status| status.code()) {
        Ok(Some(0)) => Ok(Said::Clean),
        Ok(Some(1)) => Ok(Said::Found(hits())),
        Ok(Some(code)) => unrun(format!("exited {code}")),
        Ok(None) => unrun("was stopped by a signal".into()),
        Err(e) => unrun(format!("did not start: {e}")),
    }
}
