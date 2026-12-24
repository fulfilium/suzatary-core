//! One run of the merge gate's live half, in the train's worktree.

use crate::data::Data;
use crate::data_tree::DataTree;
use crate::lock::Lock;
use crate::oid::Oid;
use crate::supervisor::{Cut, Supervisor};
use crate::{Ended, Error, Table, git};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The train's own test seams and signing keys, and the variables it hands its own children: a
/// gate is handed none.
pub(crate) const TRAIN_READS: [&str; 5] = [
    "SUZATARY_TRAIN_BIN",
    "SUZATARY_TRAIN_GATE",
    "SUZATARY_BOX_KEY",
    "SUZATARY_AGENT_KEY",
    "SUZATARY_DEDUP_KEY",
];
/// The directory of the `train.sh` that ran the tool, whose scripts the train runs.
pub(crate) const SCRIPTS: &str = "SUZATARY_SCRIPTS";

/// The gate a guard runs in place of the tree's (`seams`).
fn stub() -> Option<PathBuf> {
    #[cfg(feature = "seams")]
    {
        std::env::var_os("SUZATARY_TRAIN_GATE")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    }
    #[cfg(not(feature = "seams"))]
    None
}

/// The train in this checkout: the runner and every resource a run owns.
pub(crate) struct Train {
    pub(crate) root: PathBuf,
    pub(crate) scripts: PathBuf,
    pub(crate) state: PathBuf,
    pub(crate) sup: Supervisor,
    pub(crate) stub: Option<PathBuf>,
    pub(crate) table: Table,
    /// What the live half reads: the owner's stores, found once from the instance file.
    pub(crate) data: Option<DataTree>,
    pub(crate) lock: Option<Lock>,
}

pub(crate) fn said(text: impl Into<String>) -> Error {
    Error::Said(text.into())
}

impl Train {
    /// The train whose gates judge against the data tree of the instance file `asked` names, or
    /// this checkout's; refused here if it is no data tree.
    pub(crate) fn new(table: Table, asked: Option<&Path>) -> Result<Train, Error> {
        let root = git::top()?;
        Ok(Train {
            scripts: std::env::var_os(SCRIPTS).map_or_else(|| root.join("scripts"), PathBuf::from),
            state: git::common_dir()?.join("train"),
            sup: Supervisor::new().map_err(|e| Error::Unrun(format!("the runner: {e}")))?,
            stub: stub(),
            table,
            data: DataTree::asked(&root, asked)?,
            lock: None,
            root,
        })
    }

    pub(crate) fn log(&self, commit: &Oid) -> Result<PathBuf, Error> {
        let logs = self.state.join("logs");
        std::fs::create_dir_all(&logs).map_err(|source| Error::Io {
            path: logs.clone(),
            source,
        })?;
        let tree = git::tree(&commit.to_string())?;
        Ok(logs.join(format!("live-{tree}.log")))
    }

    /// The live half of `commit`, every step whatever one finds, its stores as `data` names them.
    /// A signal stops it, and the stop is the error.
    pub(crate) fn gate(&mut self, commit: &Oid, data: &Data) -> Result<Ended, Error> {
        let log = self.log(commit)?;
        if !self.worktree_open(commit) {
            eprintln!("train: no worktree could be made at {}", commit.short());
            self.worktree_close();
            return Ok(Ended::Unjudged);
        }
        let gate = self.merge_gate(data);
        let (status, cut) = self.sup.run(gate, &log, None, |child| {
            let group = child.group().as_raw_nonzero();
            eprintln!("train: the live half runs as process group {group}");
        });
        self.worktree_close();
        match cut {
            Some(Cut::Signal(signal)) => Err(Error::Stopped(signal.as_raw())),
            Some(Cut::Bound) | None => Ok(Ended::of(status)),
        }
    }

    /// The merge gate in the worktree, with none of what the train reads for itself.
    fn merge_gate(&self, data: &Data) -> Command {
        let worktree = self.state.join("worktree");
        let gate = self.stub.clone();
        let mut cmd = Command::new(gate.unwrap_or_else(|| worktree.join("scripts/merge-gate.sh")));
        cmd.args(["--nightly", "--only-live"]);
        for name in TRAIN_READS.into_iter().chain([SCRIPTS]) {
            cmd.env_remove(name);
        }
        if let Some(tree) = &self.data {
            cmd.env("SUZATARY_INSTANCE", tree.instance());
        }
        // In every live step's pass key, so a pass is kept for the data it was judged at.
        cmd.env("SUZATARY_GATE_DATA", data.to_string());
        cmd.env("SUZATARY_GATE_EVIDENCE", self.state.join("logs/evidence"));
        cmd.current_dir(worktree);
        cmd
    }

    /// One worktree path, so cargo's fingerprints, which name it, hold; the target moves in.
    fn worktree_open(&self, commit: &Oid) -> bool {
        self.worktree_close();
        let (worktree, target) = (self.state.join("worktree"), self.state.join("target"));
        let commit = commit.to_string();
        let add = [OsStr::new("worktree"), "add".as_ref(), "--quiet".as_ref()];
        let add = [
            &add[..],
            &["--detach".as_ref(), worktree.as_os_str(), commit.as_ref()],
        ]
        .concat();
        git::holds(&add).unwrap_or(false)
            && (!target.is_dir()
                || std::fs::create_dir_all(worktree.join("app"))
                    .and_then(|()| std::fs::rename(&target, worktree.join("app/target")))
                    .is_ok())
    }

    /// The worktree gone, its target kept; safe when there is none.
    fn worktree_close(&self) {
        let (worktree, target) = (self.state.join("worktree"), self.state.join("target"));
        let built = worktree.join("app/target");
        if built.is_dir() && !target.exists() {
            let _ = std::fs::rename(&built, &target);
        }
        let remove = [
            OsStr::new("worktree"),
            "remove".as_ref(),
            "--force".as_ref(),
        ];
        if worktree.exists()
            && !git::holds(&[&remove[..], &[worktree.as_os_str()]].concat()).unwrap_or(false)
        {
            let _ = std::fs::remove_dir_all(&worktree);
        }
        let _ = git::holds(&["worktree", "prune"]);
    }
}
