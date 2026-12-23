//! The nightly gate.

use crate::data::{Beside, Data};
use crate::gate_run::{SCRIPTS, TRAIN_READS, Train, said};
use crate::instant::Instant;
use crate::job_log::Red;
use crate::lock::Holder;
use crate::oid::Oid;
use crate::{Ended, Error, Half, Reading, Row, Scope, Seen, git};

impl Train {
    /// A nightly gate's start: inside `.#triage` with nothing beside it, the lock taken (after a
    /// running train's), origin fetched; the data it judges at, read once.
    fn begin(&mut self) -> Result<Data, Error> {
        Train::environment("nightly")?;
        let held = Holder {
            state: &self.state,
            verb: "nightly",
        }
        .take();
        self.lock = Some(match held {
            Err(Error::Busy(_)) => {
                eprintln!("train: a train is running here: the nightly gate waits for it");
                let state = self.state.clone();
                let wait = move || {
                    Holder {
                        state: &state,
                        verb: "nightly",
                    }
                    .wait()
                };
                self.sup
                    .until(wait)
                    .map_err(|signal| Error::Stopped(signal.as_raw()))??
            }
            held => held?,
        });
        if !git::act(&["fetch", "--quiet", "--tags", "origin", "master"])? {
            return Err(said("origin could not be fetched (above)."));
        }
        let data = Data::now(self.data.as_ref())?;
        eprintln!(
            "train: the live half is judged at the stores' digest {}",
            data.short()
        );
        Ok(data)
    }

    /// Refused outside `.#triage` or with an inherited variable a gate's steps read.
    pub(crate) fn environment(verb: &str) -> Result<(), Error> {
        let var = |name| std::env::var(name).unwrap_or_default();
        if var("IN_NIX_SHELL").is_empty() || var("SUZATARY_SHELL") != "triage" {
            return Err(said(format!(
                "a gate runs inside the .#triage shell, whose tools are what it tests with: nix \
                 develop .#triage -c scripts/train.sh {verb}"
            )));
        }
        let sets = var("SUZATARY_SHELL_SETS");
        let shell = ["SUZATARY_SHELL", "SUZATARY_SHELL_SETS", "SUZATARY_INSTANCE"];
        let allowed: Vec<&str> = shell
            .into_iter()
            .chain(["SUZATARY_GATE_SERIAL"])
            .chain([SCRIPTS])
            .chain(TRAIN_READS)
            .chain(sets.split_whitespace())
            .collect();
        let found: Vec<String> = std::env::vars_os()
            .filter_map(|(name, _)| name.into_string().ok())
            .filter(|name| read_by_steps(name) && !allowed.contains(&name.as_str()))
            .collect();
        if !found.is_empty() {
            let found = found.join(" ");
            return Err(said(format!(
                "the caller exported {found}, which the gate's steps read and the .#triage shell \
                 does not set, so the gate would test something beside the tree: unset {found} \
                 and gate again."
            )));
        }
        Ok(())
    }

    /// What a red half's log says.
    pub fn red(&self, commit: &Oid) -> Result<Red, Error> {
        Ok(Red::of(&read_or_empty(&self.log(commit)?)?))
    }

    /// `nightly`: the live half of origin/master, full, every step whatever one finds; a red half
    /// files a todo (`report`). The tree half runs on GitHub (`gate.yml`). It waits for a running
    /// train's lock.
    pub fn nightly(&mut self) -> Result<u8, Error> {
        let data = self.begin()?;
        let commit = git::commit("origin/master")?;
        let tree = git::tree(&commit.to_string())?;
        match self.gate(&commit, &data)? {
            Ended::Unjudged => {}
            Ended::Judged(outcome) => {
                let row = Row {
                    outcome,
                    commit: commit.clone(),
                    at: Instant::now(),
                    beside: Beside::Data(data),
                };
                self.table.write(Half::Live, Scope::Full, &tree, &row)?;
            }
        }
        match self.table.read(Half::Live, Seen::Full, &tree)? {
            Reading::Agreed(outcome) => self.report_nightly(&commit, outcome),
            Reading::Unjudged | Reading::Finding => Err(said(format!(
                "the live half gave no verdict on origin/master {}; the logs are in {}/.",
                commit.short(),
                self.state.join("logs").display()
            ))),
        }
    }
}

/// Whether a gate's steps read the variable `name`, so a gate run with it set by its caller would
/// test something beside the tree.
pub(crate) fn read_by_steps(name: &str) -> bool {
    ["SUZATARY_", "CARGO", "RUST", "PROPTEST_", "TYPST"]
        .iter()
        .any(|f| name.starts_with(f))
        || [
            "NODE_OPTIONS",
            "LD_PRELOAD",
            "LD_LIBRARY_PATH",
            "LIBRARY_PATH",
        ]
        .contains(&name)
}

/// A file's text, or nothing where there is no such file; any other failure is the read's.
fn read_or_empty(path: &std::path::Path) -> Result<String, Error> {
    match std::fs::read_to_string(path) {
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(source) => Err(Error::Io {
            path: path.to_owned(),
            source,
        }),
        Ok(text) => Ok(text),
    }
}
