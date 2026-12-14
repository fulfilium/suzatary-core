//! The verbs that run a gate: `nightly`, `failing` and `locked`.

use crate::data::Data;
use crate::gate_run::{Depth, Kept, SCRIPTS, TRAIN_READS, Train, said};
use crate::gating::Plan;
use crate::job_log::Red;
use crate::lock::Holder;
use crate::oid::Oid;
use crate::{Error, Half, Outcome, Reading, git};

impl Train {
    /// A nightly gate's start: inside `.#triage` with nothing beside it, the lock taken (after a
    /// running train's), origin fetched, and the data its live rows are judged at read once.
    fn begin(&mut self) -> Result<(), Error> {
        Train::environment("nightly")?;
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
        let data = Data::now(self.data.as_ref())?;
        eprintln!(
            "train: the live half is judged at the stores' digest {}",
            data.short()
        );
        self.depth = Depth::Kept(Kept::Nightly, data);
        Ok(())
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
    pub fn red(&self, half: Half, commit: &Oid) -> Result<Red, Error> {
        Ok(Red::of(&read_or_empty(&self.log(half, commit)?)?))
    }

    /// The file that holds what a red half's log says, named from the checkout.
    pub fn red_logs(&self, half: Half, commit: &Oid) -> Result<Vec<String>, Error> {
        let log = self.log(half, commit)?;
        let named = log.strip_prefix(&self.root).unwrap_or(&log);
        Ok(vec![named.display().to_string()])
    }

    /// `nightly`: the live half of origin/master, full, every step whatever one finds; a red half
    /// files a todo (`report`). The tree half runs on GitHub (`gate.yml`). It waits for a running
    /// train's lock.
    pub fn nightly(&mut self) -> Result<u8, Error> {
        self.begin()?;
        let commit = git::commit("origin/master")?;
        self.run(Plan::nightly(commit.clone()))?;
        let (mut reds, mut silent) = (Vec::new(), Vec::new());
        for half in NIGHTLY {
            match self.reading(half, &commit)? {
                Reading::Agreed(Outcome::Green) => {}
                Reading::Agreed(Outcome::Red) => reds.push(half),
                Reading::Unjudged | Reading::Finding => silent.push(half.name()),
            }
        }
        // A night with no red and a half that said nothing did not pass: the report would say so.
        let status = if !reds.is_empty() || silent.is_empty() {
            self.report_nightly(&commit, &reds)?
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
}

/// The halves the nightly gates on the box.
pub(crate) const NIGHTLY: [Half; 1] = [Half::Live];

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
