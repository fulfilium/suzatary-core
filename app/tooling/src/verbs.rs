//! The verbs that run a gate: `nightly`, `failing` and `locked`.

use crate::data::Data;
use crate::gate_run::{Depth, HOLDER, Kept, SCRIPTS, TRAIN_READS, Train, said};
use crate::gating::Plan;
use crate::job_log::Red;
use crate::lock::Holder;
use crate::oid::Oid;
use crate::{Error, Half, Outcome, Reading, git};
use std::process::Command;

impl Train {
    /// A nightly gate's start: inside `.#triage` with nothing beside it, the lock taken (after a
    /// running train's), origin fetched, and the data its live rows are judged at read once.
    fn begin(&mut self) -> Result<(), Error> {
        self.environment("nightly")?;
        self.lock = Some(match self.holder("nightly").take() {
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
        let data = Data::of_checkout(&self.root)?;
        eprintln!(
            "train: the live half is judged at the stores' digest {}",
            data.short()
        );
        self.depth = Depth::Kept(Kept::Nightly, data);
        Ok(())
    }

    /// Refused outside `.#triage` or with an inherited variable a gate's steps read; the data
    /// tree's instance made absolute for the gates.
    pub(crate) fn environment(&mut self, verb: &str) -> Result<(), Error> {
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
        let reads = |name: &str| {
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
        };
        let found: Vec<String> = std::env::vars_os()
            .filter_map(|(name, _)| name.into_string().ok())
            .filter(|name| reads(name) && !allowed.contains(&name.as_str()))
            .collect();
        if !found.is_empty() {
            let found = found.join(" ");
            return Err(said(format!(
                "the caller exported {found}, which the gate's steps read and the .#triage shell \
                 does not set, so the gate would test something beside the tree: unset {found} \
                 and gate again."
            )));
        }
        let link = self.root.join("instance.toml");
        if var("SUZATARY_INSTANCE").is_empty() && link.exists() {
            self.instance = link.canonicalize().ok();
        }
        Ok(())
    }

    /// `scripts/train.sh <verb>` under this train's lock: its status.
    fn shell(&mut self, verb: &[&str]) -> Result<u8, Error> {
        let mut cmd = Command::new(self.scripts.join("train.sh"));
        cmd.args(verb).env(HOLDER, std::process::id().to_string());
        self.attend(cmd)
    }

    /// What a red half's log says.
    pub fn red(&self, half: Half, commit: &Oid) -> Result<Red, Error> {
        Ok(Red::of(&read_or_empty(&self.log(half, commit)?)?))
    }

    /// The file that holds what a red half's log says, named from the checkout.
    pub fn red_logs(&self, half: Half, commit: &Oid) -> Result<Vec<String>, Error> {
        let log = self.log(half, commit)?;
        let named = log.strip_prefix(&self.root).unwrap_or(&log);
        Ok(vec![named.display().to_string()])
    }

    /// `nightly`: both halves of origin/master, full, neither stopping the other; a red half files
    /// a todo (`train.sh nightly-report`). It waits for a running train's lock.
    pub fn nightly(&mut self) -> Result<u8, Error> {
        self.begin()?;
        let commit = git::commit("origin/master")?;
        self.run(Plan::nightly(commit.clone()))?;
        let commit_word = commit.to_string();
        let (mut report, mut silent) = (vec!["nightly-report", &commit_word], Vec::new());
        for half in Half::BOTH {
            match self.reading(half, &commit)? {
                Reading::Agreed(Outcome::Green) => {}
                Reading::Agreed(Outcome::Red) => report.push(half.name()),
                Reading::Unjudged | Reading::Finding => silent.push(half.name()),
            }
        }
        // A night with no red and a half that said nothing did not pass: the report would say so.
        let status = if report.len() > 2 || silent.is_empty() {
            self.shell(&report)?
        } else {
            0
        };
        if !silent.is_empty() {
            return Err(said(format!(
                "the {} half gave no verdict on origin/master {}; the logs are in {}/.",
                silent.join(" "),
                commit.short(),
                self.state.join("logs").display()
            )));
        }
        Ok(status)
    }

    /// `locked <verb> -- <command>...`: the command run under the train's lock, a signal passed on
    /// to it; its status.
    pub fn locked(&mut self, verb: &str, command: &[String]) -> Result<u8, Error> {
        self.lock = Some(self.holder(verb).take()?);
        let mut cmd = Command::new(&command[0]);
        cmd.args(&command[1..])
            .env(HOLDER, std::process::id().to_string());
        self.attend(cmd)
    }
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
