//! One run of the gate's steps: a half's lanes side by side, a lane's steps one after another, a
//! heavy step alone on the machine, and every step's outcome.

use super::kept::{Planned, Planner, Scope, passed_on, with_outputs, with_suffix};
use super::table::{HEAVY, OUTPUTS_MAKER, STEPS, STOPS};
use super::{Caller, Env, Half, Lane, Reads, Skip, Step, TestDir, Units};
use crate::lock::Lock;
use crate::supervisor::{Child, Status};
use rustix::process::Signal;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fmt::Write as _;
use std::fs::File;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// What one step of a run came to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Outcome {
    Ok {
        took: u64,
        of: String,
    },
    Failed {
        status: Status,
        took: u64,
        of: String,
    },
    /// A 75 under `SUZATARY_GATE_BUILDS=cache`: a build no cache held, so no verdict.
    Missed {
        took: u64,
        of: String,
    },
    Kept,
    Skipped(Skip, Half),
    Stopped(By),
}

impl Outcome {
    /// What the report says of it, after its name.
    fn said(&self) -> String {
        match self {
            Outcome::Ok { took, of } => format!("ok  {took:>4}s{of}"),
            Outcome::Failed {
                status: Status::Read(code),
                took,
                of,
            } => format!("FAILED ({code})  {took:>4}s{of}"),
            // No status was read: the step did not start, or its lane did not end.
            Outcome::Failed {
                status: Status::Unread,
                ..
            } => "FAILED (no row)".into(),
            Outcome::Missed { took, of } => format!("missed (75)  {took:>4}s{of}"),
            Outcome::Kept => "ok  kept".into(),
            Outcome::Skipped(Skip::OtherHalf, half) => format!("skipped ({} half)", half.name()),
            Outcome::Skipped(Skip::Unnamed, _) => "skipped (not named by --steps)".into(),
            Outcome::Skipped(Skip::DeploysOwn, _) => {
                "skipped (the deploy runs it at its end)".into()
            }
            Outcome::Stopped(By::Step(by)) => format!("stopped (by {by})"),
            Outcome::Stopped(By::Signal(signal)) => format!("stopped (by signal {signal})"),
        }
    }

    pub(crate) fn row(&self, name: &str) -> String {
        format!("{name:<16} {}", self.said())
    }
}

/// What stopped a run: a red step of `STOPS`, or a signal to the gate.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum By {
    Step(&'static str),
    Signal(i32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Course {
    Going,
    Stopped(By),
}

/// How a half's lanes share the machine: side by side, a heavy step at a time in `HEAVY`'s order,
/// or one lane after another (`SUZATARY_GATE_SERIAL=1`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Sharing {
    Weighted,
    Serial,
}

/// Where the builds of the public tree come from: built here, or from the binary cache alone,
/// where a 75 is a build no cache held.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Builds {
    Here,
    Cache,
}

/// Whether a red step of `STOPS` ends its half: a nightly runs every step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Stops {
    Half,
    Never,
}

/// How a run is asked to run.
pub(crate) struct Settings {
    pub(crate) sharing: Sharing,
    pub(crate) builds: Builds,
    pub(crate) program: Program,
    pub(crate) caller: Caller,
}

/// What runs in a step's place: its command in the gate's shell, or a stub with its name.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Program {
    Shell,
    Stub(PathBuf),
}

/// Where a red step's screenshots and servers' output stay, by the commit's first 12 digits.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Evidence {
    Dropped,
    Kept { dir: PathBuf, head: String },
}

/// The newest red steps' evidence kept.
const EVIDENCE_KEPT: usize = 10;

/// From a stop's TERM to its KILL: under the train's, so the gate's lanes are gone first.
const GRACE: Duration = Duration::from_secs(5);

/// The shell a step's command runs in: the gate's functions and the run's declarations, then the
/// command; what the step exported goes on to the next step of its lane.
const PRELUDE: &str = r#"set -uo pipefail
logs="$2" lane="$3"
. "$1" && . "$logs/declared" || exit
shift 3
"$@"
code=$?
env -0 >"$lane"
exit "$code""#;

/// The variables a step is given for itself, which its lane does not pass on: bash's own, too.
const OWN: &[&str] = &[
    "SUZATARY_INSTANCE",
    "SUZATARY_DATA_TREE",
    "SUZATARY_E2E_READS",
    "SUZATARY_E2E_SHOTS",
    "SUZATARY_GATE_UNITS",
    "SUZATARY_GATE_ROW",
    "SHLVL",
    "_",
    "PWD",
    "OLDPWD",
];

/// What a lane knows of a step before it starts it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Prepared {
    Planned(Planned),
    /// Kept by the content of web-inputs' outputs, so planned as it starts.
    Late,
}

/// A step a lane ran: its outcome and the passes it keeps (with web-inputs' outputs).
pub(crate) struct Done {
    pub(crate) at: usize,
    pub(crate) outcome: Outcome,
    pub(crate) made: Vec<(PathBuf, Option<PathBuf>)>,
    pub(crate) outputs: String,
    pub(crate) evidence: Option<PathBuf>,
}

struct Shared {
    course: Course,
    running: Vec<Child>,
    /// The heavy steps whose turn ended.
    turned: BTreeSet<&'static str>,
    /// web-inputs' outputs as tree entries, once it named them.
    outputs: String,
}

/// One run of the gate in the checkout at `root`.
pub(crate) struct Run<'a> {
    root: &'a Path,
    logs: &'a Path,
    settings: Settings,
    stops: Stops,
    evidence: Evidence,
    heavy_lock: PathBuf,
    /// The planner of a run that keeps passes.
    planner: Option<Planner<'a>>,
    shared: Mutex<Shared>,
    changed: Condvar,
    print: Mutex<()>,
}

impl<'a> Run<'a> {
    /// A run in the checkout at `root`, its steps' logs and declarations in `logs`.
    pub(crate) fn new(
        (root, logs): (&'a Path, &'a Path),
        settings: Settings,
        stops: Stops,
        evidence: Evidence,
        heavy_lock: PathBuf,
        planner: Option<Planner<'a>>,
    ) -> Run<'a> {
        Run {
            root,
            logs,
            settings,
            stops,
            evidence,
            heavy_lock,
            planner,
            shared: Mutex::new(Shared {
                course: Course::Going,
                running: Vec::new(),
                turned: BTreeSet::new(),
                outputs: String::new(),
            }),
            changed: Condvar::new(),
            print: Mutex::new(()),
        }
    }

    fn shared(&self) -> MutexGuard<'_, Shared> {
        self.shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The signal that stopped the run, if one did.
    pub(crate) fn signalled(&self) -> Option<i32> {
        match self.shared().course {
            Course::Stopped(By::Signal(signal)) => Some(signal),
            Course::Stopped(By::Step(_)) | Course::Going => None,
        }
    }

    /// Stops the run: no lane starts another step, and every running step's group is sent TERM,
    /// then KILL after the grace. The first stop names the run's.
    pub(crate) fn stop(&self, by: By) {
        let mut shared = self.shared();
        if shared.course != Course::Going {
            return;
        }
        shared.course = Course::Stopped(by);
        let groups = shared.running.clone();
        drop(shared);
        self.changed.notify_all();
        for group in &groups {
            group.signal(Signal::TERM);
        }
        std::thread::spawn(move || {
            std::thread::sleep(GRACE);
            for group in groups {
                group.signal(Signal::KILL);
            }
        });
    }

    /// Waits until `ready` holds of the shared state or the run stops, polling `ready` at least
    /// every tenth of a second; whether it stopped.
    fn wait(&self, mut ready: impl FnMut(&Shared) -> bool) -> Course {
        let mut shared = self.shared();
        loop {
            if shared.course != Course::Going || ready(&shared) {
                return shared.course;
            }
            shared = self
                .changed
                .wait_timeout(shared, Duration::from_millis(100))
                .map_or_else(|e| e.into_inner().0, |(s, _)| s);
        }
    }

    /// Runs `half`'s steps, each as `prepared` says (`None`: not chosen); each step chosen gets
    /// exactly one outcome.
    pub(crate) fn half(&self, half: Half, prepared: &[Option<Prepared>], env: &Env) -> Vec<Done> {
        let mut lanes: Vec<Lane> = Vec::new();
        for step in STEPS.iter().filter(|s| s.half == half) {
            if !lanes.contains(&step.lane) {
                lanes.push(step.lane);
            }
        }
        let steps = |lane: Lane| -> Vec<(usize, Prepared)> {
            STEPS
                .iter()
                .enumerate()
                .filter(|(_, s)| s.half == half && s.lane == lane)
                .filter_map(|(at, _)| prepared[at].clone().map(|p| (at, p)))
                .collect()
        };
        let after = match self.settings.sharing {
            Sharing::Weighted => turns(half, prepared),
            Sharing::Serial => BTreeMap::new(),
        };
        let (quiet, beside): (Vec<Lane>, Vec<Lane>) =
            lanes.into_iter().partition(|l| *l == Lane::Quiet);
        let mut done = Vec::new();
        match self.settings.sharing {
            Sharing::Weighted => std::thread::scope(|scope| {
                let lanes: Vec<_> = beside
                    .iter()
                    .map(|lane| {
                        let (steps, env, after) = (steps(*lane), env.clone(), &after);
                        scope.spawn(move || self.lane(steps, env, after))
                    })
                    .collect();
                for lane in lanes {
                    done.extend(lane.join().unwrap_or_default());
                }
            }),
            Sharing::Serial => {
                for lane in &beside {
                    done.extend(self.lane(steps(*lane), env.clone(), &after));
                }
            }
        }
        for lane in quiet {
            done.extend(self.lane(steps(lane), env.clone(), &after));
        }
        done
    }

    /// A lane's steps in order, what each exports passed on to the next; once the run stops, each
    /// step not run is stopped.
    fn lane(
        &self,
        steps: Vec<(usize, Prepared)>,
        mut env: Env,
        after: &BTreeMap<&'static str, &'static str>,
    ) -> Vec<Done> {
        steps
            .into_iter()
            .map(|(at, prepared)| {
                let course = self.shared().course;
                match course {
                    Course::Stopped(by) => Done {
                        at,
                        outcome: Outcome::Stopped(by),
                        made: Vec::new(),
                        outputs: String::new(),
                        evidence: None,
                    },
                    Course::Going => self.step(at, prepared, &mut env, after.get(STEPS[at].name)),
                }
            })
            .collect()
    }

    fn step(
        &self,
        at: usize,
        prepared: Prepared,
        env: &mut Env,
        after: Option<&&'static str>,
    ) -> Done {
        let step = &STEPS[at];
        let name = step.name;
        let (planned, tree) = self.planned(step, prepared, env);
        let mut done = Done {
            at,
            outcome: Outcome::Kept,
            made: Vec::new(),
            outputs: String::new(),
            evidence: None,
        };
        let (scope, keeps) = match planned {
            Planned::Kept { first } => {
                if name == OUTPUTS_MAKER {
                    let memo = std::fs::read_to_string(with_suffix(&first, ".outputs"));
                    self.shared().outputs = memo.unwrap_or_default();
                }
                let _ = File::create(self.logs.join(format!("{name}.kept")));
                eprintln!(
                    "==> {name}: kept, its inputs passed on {}",
                    passed_on(&first)
                );
                return done;
            }
            Planned::Runs { scope, keeps } => (scope, keeps),
        };
        let mut start = Instant::now();
        let heavy = match self.machine(name, after) {
            Ok(heavy) => heavy,
            Err(by) => {
                done.outcome = Outcome::Stopped(by);
                return done;
            }
        };
        let mut of = String::new();
        if heavy.is_some() && start.elapsed().as_secs() > 0 {
            of = format!(" (waited {}s)", start.elapsed().as_secs());
            start = Instant::now();
        }
        eprintln!("==> {name} ({} lane)", step.lane.name());
        let (mut own, fetched, shots) = self.given(step, env, &scope, &mut of);
        // Where a step may write the words its red row ends with.
        let row = self.logs.join(format!("row-{name}"));
        own.insert("SUZATARY_GATE_ROW".into(), row.clone().into());
        let status = self.spawn(step, &own);
        let took = start.elapsed().as_secs();
        drop(heavy);
        let status = match status {
            Ok(status) => status,
            Err(by) => {
                done.outcome = Outcome::Stopped(by);
                return done;
            }
        };
        if let Some(shots) = shots {
            done.evidence = evidence(&shots, status);
        }
        done.outcome = match (status, self.settings.builds) {
            (Status::Read(0), _) => Outcome::Ok { took, of },
            (Status::Read(75), Builds::Cache) => Outcome::Missed { took, of },
            (status, Builds::Here | Builds::Cache) => {
                if let Ok(words) = std::fs::read_to_string(&row) {
                    let _ = write!(of, ": {words}");
                }
                Outcome::Failed { status, took, of }
            }
        };
        self.shared().turned.insert(name);
        self.changed.notify_all();
        if let Outcome::Ok { .. } = done.outcome {
            if let Some(keys) = self.planner.as_ref().map(|p| p.keys) {
                done.made = keys.made(step, &tree, &keeps, &fetched);
            }
            if name == OUTPUTS_MAKER {
                done.outputs = self.outputs_now(env, name).unwrap_or_default();
                self.shared().outputs.clone_from(&done.outputs);
            }
        }
        self.pass_on(name, env);
        self.said(name, &done.outcome);
        if let Outcome::Failed { .. } = done.outcome
            && STOPS.contains(&name)
            && self.stops == Stops::Half
        {
            self.stop(By::Step(name));
        }
        done
    }

    /// A heavy step's hold of the machine: after the heavy step named before it, the lock every
    /// worktree's gate shares. A light step holds nothing.
    fn machine(
        &self,
        name: &'static str,
        after: Option<&&'static str>,
    ) -> Result<Option<Lock>, By> {
        if !HEAVY.contains(&name) {
            return Ok(None);
        }
        if let Some(after) = after.filter(|a| !self.shared().turned.contains(**a)) {
            eprintln!("==> {name} waits for its turn, after {after}");
            if let Course::Stopped(by) = self.wait(|s| s.turned.contains(*after)) {
                return Err(by);
            }
        }
        self.heavy(name)
    }

    /// The environment a step is given beside its lane's, the directory its scenes record what
    /// they fetched in, and where its evidence goes.
    fn given(
        &self,
        step: &Step,
        lane: &Env,
        scope: &Scope,
        of: &mut String,
    ) -> (Env, PathBuf, Option<PathBuf>) {
        let name = step.name;
        let mut own = lane.clone();
        if step.half == Half::Tree {
            let instance = self.logs.join("no-data-tree/instance.toml");
            own.insert("SUZATARY_INSTANCE".into(), instance.into());
            own.insert("SUZATARY_DATA_TREE".into(), OsString::new());
        }
        let fetched = self.logs.join(format!("reads-{name}"));
        if step.reads == Reads::Units(Units::Files(TestDir::E2e)) {
            own.insert("SUZATARY_E2E_READS".into(), fetched.clone().into());
        }
        let shots = match &self.evidence {
            Evidence::Kept { dir, head } => {
                let shots = dir.join(format!("{name}-{head}"));
                let _ = std::fs::remove_dir_all(&shots);
                own.insert("SUZATARY_E2E_SHOTS".into(), shots.clone().into());
                Some(shots)
            }
            Evidence::Dropped => None,
        };
        match scope {
            Scope::Whole => {}
            Scope::Unread => of.push_str(" (whole: its units could not be read)"),
            Scope::Units { run, of: all } => {
                let units = run.join(" ");
                own.insert("SUZATARY_GATE_UNITS".into(), units.clone().into());
                let _ = write!(of, " ({} of {all} units)", run.len());
                eprintln!("==> {name} runs the units whose inputs moved: {units}");
            }
        }
        (own, fetched, shots)
    }

    /// A step's outcome and its log, whole, never interleaved with another's.
    fn said(&self, name: &str, outcome: &Outcome) {
        let _printing = self.print.lock();
        eprintln!("==> {name}: {}", outcome.said());
        if let Ok(mut log) = File::open(self.logs.join(name)) {
            let _ = std::io::copy(&mut log, &mut std::io::stderr());
        }
    }

    /// The step's plan and the tree its passes are keyed over: a late step's planned now, over
    /// HEAD's tree with web-inputs' outputs, or whole when they cannot be named.
    fn planned(&self, step: &Step, prepared: Prepared, env: &Env) -> (Planned, Cow<'a, str>) {
        let Some(planner) = &self.planner else {
            return (Planned::WHOLE, Cow::Borrowed(""));
        };
        match prepared {
            Prepared::Planned(plan) => (plan, Cow::Borrowed(&planner.keys.tree)),
            Prepared::Late => {
                let memo = self.shared().outputs.clone();
                let outputs = if memo.is_empty() {
                    self.outputs_now(env, step.name)
                } else {
                    Some(memo)
                };
                if let Some(outputs) = outputs {
                    let tree = with_outputs(&planner.keys.tree, &outputs);
                    (planner.plan(step, &tree), Cow::Owned(tree))
                } else {
                    eprintln!(
                        "==> {}: the outputs it loads could not be named, so it runs whole",
                        step.name
                    );
                    (Planned::WHOLE, Cow::Borrowed(""))
                }
            }
        }
    }

    /// The heavy lock every worktree's gate shares, once no other heavy step holds it; `None`
    /// where its file cannot be locked, and the step runs without it.
    fn heavy(&self, name: &str) -> Result<Option<Lock>, By> {
        let path = &self.heavy_lock;
        let mut asked = Lock::attempt(path);
        if let Ok(None) = asked {
            let holder = std::fs::read_to_string(path).unwrap_or_default();
            eprintln!("==> {name} waits for the heavy step {}", holder.trim_end());
            if let Course::Stopped(by) = self.wait(|_| {
                asked = Lock::attempt(path);
                !matches!(asked, Ok(None))
            }) {
                return Err(by);
            }
        }
        let Ok(held) = asked else {
            return Ok(None);
        };
        let _ = std::fs::write(path, format!("{name}\n"));
        Ok(held)
    }

    /// The step run, its output in its log; its status, or what stopped the run first.
    fn spawn(&self, step: &Step, env: &Env) -> Result<Status, By> {
        let log = self.logs.join(step.name);
        let mut cmd = match &self.settings.program {
            Program::Stub(stub) => {
                let mut cmd = Command::new(stub);
                cmd.arg(step.name);
                cmd
            }
            Program::Shell => self.shell(&format!("{}.env", step.name), &step.command.words()),
        };
        cmd.env_clear().envs(env).current_dir(self.root);
        let child = {
            let mut shared = self.shared();
            if let Course::Stopped(by) = shared.course {
                return Err(by);
            }
            let started = File::create(&log)
                .and_then(|out| Ok((out.try_clone()?, out)))
                .and_then(|(out, err)| Child::lead(cmd.stdout(out).stderr(err)));
            match started {
                Ok(child) => {
                    shared.running.push(child);
                    child
                }
                Err(e) => {
                    let _ = std::fs::write(&log, format!("{e}\n"));
                    return Ok(Status::Unread);
                }
            }
        };
        let status = child.reap(GRACE);
        let mut shared = self.shared();
        shared.running.retain(|c| c.group() != child.group());
        match shared.course {
            Course::Stopped(by) => Err(by),
            Course::Going => Ok(status),
        }
    }

    /// `bash` running `words` after the prelude, what it exports written to `<logs>/<env>`.
    fn shell(&self, env: &str, words: &[String]) -> Command {
        let mut cmd = Command::new("bash");
        cmd.args(["-c", PRELUDE, "merge-gate.sh"])
            .arg(self.root.join("scripts/merge-gate.sh"))
            .arg(self.logs)
            .arg(self.logs.join(env))
            .args(words);
        cmd
    }

    /// web-inputs' outputs as tree entries, by the gate's `outputs_now`; none when they cannot
    /// be named.
    fn outputs_now(&self, env: &Env, by: &str) -> Option<String> {
        let mut cmd = match &self.settings.program {
            Program::Stub(stub) => {
                let mut outputs = stub.clone().into_os_string();
                outputs.push(".outputs");
                return match std::fs::read_to_string(&outputs) {
                    Ok(text) => Some(text),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(String::new()),
                    Err(_) => None,
                };
            }
            Program::Shell => self.shell(&format!("outputs-{by}.env"), &["outputs_now".into()]),
        };
        let out = cmd
            .env_clear()
            .envs(env)
            .current_dir(self.root)
            .stdin(Stdio::null())
            .stderr(Stdio::inherit())
            .output()
            .ok()?;
        out.status.success().then(|| {
            String::from_utf8_lossy(&out.stdout)
                .trim_end_matches('\n')
                .to_owned()
        })
    }

    /// What `name` exported, passed on to its lane's next step; the variables it was given for
    /// itself are its lane's again.
    fn pass_on(&self, name: &str, lane: &mut Env) {
        let Ok(bytes) = std::fs::read(self.logs.join(format!("{name}.env"))) else {
            return;
        };
        let mut after: Env = bytes
            .split(|b| *b == 0)
            .filter_map(|entry| {
                let at = entry.iter().position(|b| *b == b'=')?;
                let (k, v) = (&entry[..at], &entry[at + 1..]);
                Some((
                    OsStr::from_bytes(k).to_owned(),
                    OsStr::from_bytes(v).to_owned(),
                ))
            })
            .collect();
        for key in OWN {
            match lane.get(OsStr::new(key)) {
                Some(value) => after.insert((*key).into(), value.clone()),
                None => after.remove(OsStr::new(key)),
            };
        }
        *lane = after;
    }
}

/// Each heavy step that runs in `half` and the heavy step named before it in `HEAVY` that does.
fn turns(half: Half, prepared: &[Option<Prepared>]) -> BTreeMap<&'static str, &'static str> {
    let mut after = BTreeMap::new();
    let mut last = None;
    for name in HEAVY {
        let Some(at) = STEPS.iter().position(|s| s.name == *name) else {
            continue;
        };
        let runs = STEPS[at].half == half
            && matches!(
                prepared[at],
                Some(Prepared::Late | Prepared::Planned(Planned::Runs { .. }))
            );
        if runs {
            if let Some(last) = last {
                after.insert(*name, last);
            }
            last = Some(*name);
        }
    }
    after
}

/// A step's evidence after it ran: a green step's removed; a red step's, if it left any, kept for
/// this user alone, the oldest beyond `EVIDENCE_KEPT` removed. The kept directory.
fn evidence(shots: &Path, status: Status) -> Option<PathBuf> {
    if status == Status::Read(0) {
        let _ = std::fs::remove_dir_all(shots);
        return None;
    }
    let _ = std::fs::remove_dir(shots);
    if !shots.is_dir() {
        return None;
    }
    private(shots);
    let mut kept: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(shots.parent()?)
        .ok()?
        .filter_map(|e| {
            let path = e.ok()?.path();
            let meta = std::fs::symlink_metadata(&path).ok()?;
            meta.is_dir()
                .then_some(path)
                .zip(meta.modified().ok())
                .map(|(p, t)| (t, p))
        })
        .collect();
    kept.sort_by(|a, b| b.cmp(a));
    for (_, old) in kept.into_iter().skip(EVIDENCE_KEPT) {
        let _ = std::fs::remove_dir_all(old);
    }
    Some(shots.to_owned())
}

/// No permission for the group or others, under `path` too.
fn private(path: &Path) {
    use std::os::unix::fs::PermissionsExt as _;
    if let Ok(meta) = std::fs::symlink_metadata(path) {
        let mode = meta.permissions().mode() & !0o077;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
        if meta.is_dir() {
            for entry in std::fs::read_dir(path).into_iter().flatten().flatten() {
                private(&entry.path());
            }
        }
    }
}

/// What the report shows of a failing step's log: its last 20 lines naming a failure, or its last
/// 20 lines when none does.
pub(crate) fn last_lines(log: &str) -> Vec<&str> {
    let lines: Vec<&str> = log.lines().collect();
    let failing: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| {
            ["FAILED", "panicked", "not ok", "✖"]
                .iter()
                .any(|w| l.contains(w))
                || l.starts_with("error")
        })
        .collect();
    let pick = if failing.is_empty() { lines } else { failing };
    pick[pick.len().saturating_sub(20)..].to_vec()
}
