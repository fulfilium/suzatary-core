//! The edge of a gate run: each `Effect` of [`gating::step`] done, and each child's end parsed
//! into its message. The verbs that run plans are in `verbs.rs`.

use crate::data::{Beside, Data};
use crate::gating::{self, Alarm, Done, Effect, Gating, Msg, Plan, Steps};
use crate::lock::{Holder, Lock};
use crate::oid::Oid;
use crate::supervisor::{Capture, Child, Event, Status, Supervisor};
use crate::{Ended, Error, Half, Reading, Row, Scope, Seen, Table, git};
use rustix::process::Signal;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

/// The train's own test seams and signing keys, and the variables it hands its own children: a
/// gate is handed none.
pub(crate) const TRAIN_READS: [&str; 9] = [
    "SUZATARY_TRAIN_BIN",
    "SUZATARY_TRAIN_GATE",
    "SUZATARY_TRAIN_GH",
    "SUZATARY_TRAIN_POLL",
    "SUZATARY_TRAIN_PUBLIC",
    "SUZATARY_BOX_KEY",
    "SUZATARY_AGENT_KEY",
    "SUZATARY_DEDUP_KEY",
    HOLDER,
];
/// The directory of the `train.sh` that ran the tool, whose scripts the train runs.
pub(crate) const SCRIPTS: &str = "SUZATARY_SCRIPTS";
/// Set in what the train runs under its lock, so `train.sh` knows it holds it.
pub(crate) const HOLDER: &str = "SUZATARY_LOCK_HOLDER";

/// Who a child is: a half's run of the gate, or a command the train runs on its own behalf.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Key {
    Gate(Half),
    Attended,
}

/// The gates' flag, and the rows they write.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kept {
    Selective,
    Nightly,
}

/// Whether a run writes rows: a gate's, at the data read when it began, or none, for a train that
/// began none.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Depth {
    Kept(Kept, Data),
    Unkept,
}

/// The guards' seams (`seams`), else the deployed train's own.
pub(crate) struct Seams {
    pub(crate) gate: Option<PathBuf>,
    pub(crate) gh: OsString,
    pub(crate) poll: Duration,
}

fn seams() -> Seams {
    #[cfg(feature = "seams")]
    {
        let var = |name| std::env::var_os(name).filter(|v| !v.is_empty());
        let number = |name, or| {
            var(name)
                .and_then(|v| v.to_str()?.parse().ok())
                .unwrap_or(or)
        };
        Seams {
            gate: var("SUZATARY_TRAIN_GATE").map(PathBuf::from),
            gh: var("SUZATARY_TRAIN_GH").unwrap_or_else(|| "gh".into()),
            poll: Duration::from_secs(number("SUZATARY_TRAIN_POLL", 60)),
        }
    }
    #[cfg(not(feature = "seams"))]
    Seams {
        gate: None,
        gh: "gh".into(),
        poll: Duration::from_mins(1),
    }
}

/// The train in this checkout: the runner and every resource a run owns.
pub struct Train {
    pub(crate) root: PathBuf,
    pub(crate) scripts: PathBuf,
    pub(crate) state: PathBuf,
    pub(crate) sup: Supervisor<Key, Alarm>,
    pub(crate) seams: Seams,
    pub(crate) table: Table,
    /// The repository `core` names on GitHub, `owner/name`.
    pub(crate) repo: Option<String>,
    pub(crate) instance: Option<PathBuf>,
    pub(crate) lock: Option<Lock>,
    pub(crate) depth: Depth,
}

/// How a run ended.
pub(crate) struct Ran {
    pub(crate) ended: [Ended; 2],
}

pub(crate) fn said(text: impl Into<String>) -> Error {
    Error::Said(text.into())
}

impl Train {
    pub fn new(table: Table) -> Result<Train, Error> {
        let root = git::top()?;
        let url = git::out(&["config", "--get", "remote.core.url"]).ok();
        Ok(Train {
            scripts: std::env::var_os(SCRIPTS).map_or_else(|| root.join("scripts"), PathBuf::from),
            state: git::common_dir()?.join("train"),
            sup: Supervisor::new().map_err(|e| Error::Unrun(format!("the runner: {e}")))?,
            seams: seams(),
            table,
            repo: url.as_deref().and_then(github_repo),
            instance: None,
            lock: None,
            depth: Depth::Unkept,
            root,
        })
    }

    pub(crate) fn holder<'a>(&'a self, verb: &'a str) -> Holder<'a> {
        Holder {
            state: &self.state,
            verb,
        }
    }

    pub(crate) fn log(&self, half: Half, commit: &Oid) -> Result<PathBuf, Error> {
        let logs = self.state.join("logs");
        std::fs::create_dir_all(&logs).map_err(|source| Error::Io {
            path: logs.clone(),
            source,
        })?;
        let tree = git::tree(&commit.to_string())?;
        Ok(logs.join(format!("{}-{tree}.log", half.name())))
    }

    /// The nightly's rows are of full gates alone.
    pub(crate) fn reading(&self, half: Half, commit: &Oid) -> Result<Reading, Error> {
        let seen = match &self.depth {
            Depth::Kept(Kept::Nightly, _) => Seen::Full,
            Depth::Kept(Kept::Selective, _) | Depth::Unkept => Seen::Any,
        };
        self.table
            .read(half, seen, &git::tree(&commit.to_string())?)
    }

    pub(crate) fn repo(&self) -> Result<&str, Error> {
        self.repo
            .as_deref()
            .ok_or_else(|| said("the remote `core` is not a GitHub repository."))
    }

    /// `cmd` in the train's own process group; a signal is passed on to it, and the train ends,
    /// stopped, once it has.
    pub(crate) fn attend(&mut self, cmd: Command) -> Result<u8, Error> {
        let child = self.sup.start(Key::Attended, cmd, Capture::Own);
        let mut stop = None;
        loop {
            match self.sup.recv() {
                Event::Signal(signal) => {
                    child.inspect(|child| child.signal(signal));
                    stop.get_or_insert(signal);
                }
                Event::Exited {
                    key: Key::Attended,
                    status,
                } => {
                    return match (stop, status) {
                        (Some(signal), _) => Err(Error::Stopped(signal.as_raw())),
                        (None, Status::Read(code)) => Ok(code),
                        (None, Status::Unread) => Err(Error::Unrun(
                            "no wait read the command's exit status".into(),
                        )),
                    };
                }
                Event::Exited { .. } | Event::Woke(_) => {}
            }
        }
    }

    /// Runs `plan` to its end. An effect that fails stops the run as a signal would, so no
    /// half outlives it, and the run's error is that effect's.
    pub(crate) fn run(&mut self, plan: Plan) -> Result<Ran, Error> {
        let commit = plan.commit.clone();
        let mut children: [Option<Child>; 2] = [None, None];
        let mut failed = None;
        let (mut gating, mut fx) = Gating::start(plan);
        loop {
            for effect in std::mem::take(&mut fx) {
                if let Err(e) = self.effect(effect, &commit, &mut children) {
                    failed.get_or_insert(e);
                }
            }
            let msg = match (gating, failed.is_some()) {
                (Gating::Done(done), _) => {
                    return match (done, failed) {
                        (_, Some(e)) => Err(e),
                        (Done::Ran(ended), None) => Ok(Ran { ended }),
                        (Done::Stopped(signal), None) => Err(Error::Stopped(signal.as_raw())),
                    };
                }
                (going @ Gating::Going(_), true) => {
                    gating = going;
                    Msg::Stop(Signal::TERM)
                }
                (going, _) => {
                    gating = going;
                    match self.sup.recv() {
                        Event::Exited {
                            key: Key::Gate(half),
                            status,
                        } => {
                            children[slot(half)] = None;
                            Msg::Ended(half, Ended::of(status))
                        }
                        Event::Exited { .. } | Event::Woke(Alarm::Poll) => continue,
                        Event::Signal(signal) => Msg::Stop(signal),
                        Event::Woke(Alarm::Grace) => Msg::Grace,
                    }
                }
            };
            (gating, fx) = gating::step(gating, msg);
        }
    }

    fn effect(
        &mut self,
        effect: Effect,
        commit: &Oid,
        children: &mut [Option<Child>; 2],
    ) -> Result<(), Error> {
        let kept = match &self.depth {
            Depth::Kept(Kept::Selective, data) => Some((Scope::Selective, data.clone())),
            Depth::Kept(Kept::Nightly, data) => Some((Scope::Full, data.clone())),
            Depth::Unkept => None,
        };
        match (effect, kept) {
            // A run that could not start has ended, its status unread: the run reaches `Done`.
            (Effect::Start(half, steps), _) => match self.start(half, steps, commit) {
                Ok(child) => children[slot(half)] = child,
                Err(e) => {
                    let (key, status) = (Key::Gate(half), Status::Unread);
                    self.sup.post(Event::Exited { key, status });
                    return Err(e);
                }
            },
            (Effect::SignalGroup(half, signal), _) => {
                children[slot(half)].inspect(|child| child.signal(signal));
            }
            (Effect::WakeGrace, _) => self.sup.wake(crate::supervisor::GRACE, Alarm::Grace),
            (Effect::Write(half, outcome), Some((scope, data))) => {
                let row = Row {
                    outcome,
                    commit: commit.clone(),
                    at: crate::instant::Instant::now(),
                    beside: Beside::of(half, &data),
                };
                let tree = git::tree(&commit.to_string())?;
                self.table.write(half, scope, &tree, &row)?;
            }
            (Effect::Write(..), None) => {}
            (Effect::RemoveWorktree, _) => self.worktree_close(),
            (Effect::Say(words), _) => eprintln!("train: {words}"),
        }
        Ok(())
    }

    fn start(&mut self, half: Half, steps: Steps, commit: &Oid) -> Result<Option<Child>, Error> {
        if !self.worktree_open(commit) {
            eprintln!("train: no worktree could be made at {}", commit.short());
            let (key, status) = (Key::Gate(half), Status::Unread);
            self.sup.post(Event::Exited { key, status });
            return Ok(None);
        }
        let cmd = self.merge_gate(half, steps);
        let child = self
            .sup
            .start(Key::Gate(half), cmd, Capture::Tee(self.log(half, commit)?));
        if let Some(Child::Group(pid)) = child {
            let (name, group) = (half.name(), pid.as_raw_nonzero());
            eprintln!("train: the {name} half runs as process group {group}");
        }
        Ok(child)
    }

    /// The merge gate in the worktree, as `half`, with none of what the train reads for itself.
    fn merge_gate(&self, half: Half, steps: Steps) -> Command {
        let worktree = self.state.join("worktree");
        let gate = self.seams.gate.clone();
        let mut cmd = Command::new(gate.unwrap_or_else(|| worktree.join("scripts/merge-gate.sh")));
        cmd.args(match &self.depth {
            Depth::Kept(Kept::Nightly, _) => &["--nightly"][..],
            Depth::Kept(Kept::Selective, _) | Depth::Unkept => &[],
        });
        cmd.arg(match half {
            Half::Tree => "--no-live",
            Half::Live => "--only-live",
        });
        if let Steps::Named(steps) = steps {
            cmd.args(["--steps", steps]);
        }
        for name in TRAIN_READS.into_iter().chain([SCRIPTS]) {
            cmd.env_remove(name);
        }
        if let Some(instance) = &self.instance {
            cmd.env("SUZATARY_INSTANCE", instance);
        }
        // In every live step's pass key, so a pass is kept for the data it was judged at.
        if let (Half::Live, Depth::Kept(_, data)) = (half, &self.depth) {
            cmd.env("SUZATARY_GATE_DATA", data.to_string());
        }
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
    pub(crate) fn worktree_close(&self) {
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

fn slot(half: Half) -> usize {
    match half {
        Half::Tree => 0,
        Half::Live => 1,
    }
}

/// `owner/name` of a GitHub remote's address.
pub(crate) fn github_repo(url: &str) -> Option<String> {
    let path = url.split_once("github.com")?.1.strip_prefix([':', '/'])?;
    let path = path.strip_suffix(".git").unwrap_or(path);
    let plain = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
    };
    match path.split('/').collect::<Vec<_>>()[..] {
        [owner, name] if plain(owner) && plain(name) => Some(path.to_owned()),
        _ => None,
    }
}
