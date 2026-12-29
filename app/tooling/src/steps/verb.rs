//! `train merge-gate`: the merge gate's flags, `--list`, `--affected` and the run of its steps,
//! as `scripts/merge-gate.sh` runs it.

use super::annotations::Annotations;
use super::kept::{Keeping, Keys, Pass, Planned, Planner, Reading, Scope, keeping};
use super::run::{
    Builds, By, Done, Evidence, Outcome, Prepared, Program, Run, Settings, Sharing, Stops,
    last_lines,
};
use super::table::{self, STEPS};
use super::{
    Checkout, Choice, Env, Halves, Moved, Reads, Selection, Step, Units, WebOutput, affected,
    tracked, unread,
};
use crate::data_tree::DataTree;
use crate::instant::Instant;
use crate::lock::Lock;
use crate::scratch::Scratch;
use crate::supervisor::Status;
use crate::{Error, Half, git, process};
use clap::{Args, Parser};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::io::Write as _;
use std::os::fd::AsFd as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Parser, Clone, PartialEq, Eq, Debug)]
#[command(name = "merge-gate")]
pub(crate) struct Asked {
    #[command(flatten)]
    depth: Deep,
    #[command(flatten)]
    chosen: Chosen,
    /// Every step: its half, what it reads beside the tree, its lane, its name, its reads (a unit
    /// step's kind, `~` and its reads as one unit) and its command; then the builds gate.yml's
    /// jobs make, the steps kept together, those kept by web-inputs' outputs and the heavy order.
    #[arg(long, exclusive = true)]
    list: bool,
    /// Each chosen step whose verdict can differ from `<rev>`'s, with the first path it reads that
    /// HEAD changes from `<rev>`, or that it reads beside the tree.
    #[arg(long, conflicts_with_all = ["full", "nightly"])]
    affected: Option<String>,
    /// The tracked paths outside `app/` that no chosen step declares it reads.
    #[arg(long, conflicts_with_all = ["full", "nightly", "affected"])]
    unread: bool,
}

#[derive(Args, Clone, PartialEq, Eq, Debug)]
struct Deep {
    /// Every step and every unit, no pass read.
    #[arg(long, conflicts_with = "nightly")]
    full: bool,
    /// `--full`, every zone and the live half's web suite whole; a red `STOPS` step stops nothing.
    #[arg(long)]
    nightly: bool,
}

#[derive(Args, Clone, PartialEq, Eq, Debug)]
struct Chosen {
    /// The tree half alone.
    #[arg(long, conflicts_with = "only_live")]
    no_live: bool,
    /// The live half alone.
    #[arg(long)]
    only_live: bool,
    /// These steps alone.
    #[arg(long, value_delimiter = ',')]
    steps: Vec<String>,
}

/// What a run reads of the passes kept, and whether a red `STOPS` step ends its half.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Depth {
    Selective,
    Full,
    Nightly,
}

enum Act {
    List,
    Affected(String),
    Unread,
    Gate(Depth),
}

impl Asked {
    pub(crate) fn parse(words: &[&str]) -> Result<Asked, Error> {
        Asked::try_parse_from(std::iter::once("merge-gate").chain(words.iter().copied()))
            .map_err(|e| Error::Usage(e.to_string()))
    }

    fn act(&self) -> Act {
        match (
            self.list,
            self.unread,
            &self.affected,
            self.depth.full,
            self.depth.nightly,
        ) {
            (true, _, _, _, _) => Act::List,
            (false, true, _, _, _) => Act::Unread,
            (false, false, Some(rev), _, _) => Act::Affected(rev.clone()),
            (false, false, None, _, true) => Act::Gate(Depth::Nightly),
            (false, false, None, true, false) => Act::Gate(Depth::Full),
            (false, false, None, false, false) => Act::Gate(Depth::Selective),
        }
    }

    fn selection(&self) -> Result<Selection, Error> {
        let halves = match (self.chosen.no_live, self.chosen.only_live) {
            (true, _) => Halves::One(Half::Tree),
            (_, true) => Halves::One(Half::Live),
            (false, false) => Halves::Both,
        };
        Selection::of(halves, self.chosen.steps.clone())
    }
}

pub(crate) fn run(asked: &Asked) -> Result<u8, Error> {
    let selection = asked.selection()?;
    let text = match asked.act() {
        Act::List => list(&Checkout::read(Path::new("."))?),
        Act::Affected(rev) => affected(
            &selection,
            &Checkout::read(Path::new("."))?,
            &changed(&rev, "HEAD")?,
        )
        .into_iter()
        .map(|(name, moved)| match moved {
            Moved::Beside => format!("{name} reads beside the tree\n"),
            Moved::Reads(path) => format!("{name} reads {path}\n"),
        })
        .collect(),
        Act::Unread => {
            let root = Path::new(".");
            unread(&selection, &Checkout::read(root)?, tracked(root)?)
                .into_iter()
                .map(|path| path + "\n")
                .collect()
        }
        Act::Gate(depth) => return gate(depth, &selection),
    };
    std::io::stdout()
        .write_all(text.as_bytes())
        .map_err(|source| Error::Io {
            path: "stdout".into(),
            source,
        })?;
    Ok(0)
}

/// The paths that differ between two commits, a renamed file's both.
fn changed(from: &str, to: &str) -> Result<Vec<String>, Error> {
    let names = git::out(&[
        "-c",
        "core.quotePath=false",
        "diff",
        "--no-renames",
        "--name-only",
        from,
        to,
    ])?;
    Ok(names.lines().map(str::to_owned).collect())
}

fn beside(step: &Step) -> String {
    if step.beside.is_empty() {
        return "nothing".into();
    }
    step.beside
        .iter()
        .map(|b| b.name())
        .collect::<Vec<_>>()
        .join(",")
}

/// A unit step's kind as `--list` names it.
fn kind(units: Units) -> String {
    match units {
        Units::Crates => "crates".into(),
        Units::Files(dir) => format!("files:{}", dir.dir()),
    }
}

fn list(checkout: &Checkout) -> String {
    let mut out = String::new();
    for step in STEPS {
        let whole = step
            .kept_by(checkout)
            .map_or_else(|| "unkept".into(), |spec| spec.words(","));
        let reads = match step.reads {
            Reads::Units(units) => format!("{}~{whole}", kind(units)),
            Reads::Paths(_) | Reads::Loads(_) | Reads::Unkept => whole,
        };
        let _ = writeln!(
            out,
            "{:<7} {:<15} {:<7} {:<16} {:<50} {}",
            step.half.name(),
            beside(step),
            step.lane.name(),
            step.name,
            reads,
            step.command.words().join(" ")
        );
    }
    let outputs = |pick: fn(&WebOutput) -> &'static str| {
        table::WEB_OUTPUTS
            .iter()
            .map(pick)
            .collect::<Vec<_>>()
            .join(" ")
    };
    let _ = writeln!(out, "build app {}", table::APP_BUILD.join(" "));
    let _ = writeln!(out, "build web {}", outputs(|o| o.output));
    let _ = writeln!(out, "build web-dev {}", outputs(|o| o.development));
    for group in table::TOGETHER {
        let _ = writeln!(out, "together {}", group.join(" "));
    }
    let late: Vec<&str> = STEPS
        .iter()
        .filter(|s| s.loads_outputs())
        .map(|s| s.name)
        .collect();
    let _ = writeln!(out, "keyed_by_outputs {}", late.join(" "));
    let _ = writeln!(out, "heavy {}", table::HEAVY.join(" "));
    out
}

/// What `gate` says before it ends with 75: the gate did not start.
fn unstarted(why: &str) -> u8 {
    eprintln!("{why}");
    75
}

/// The tools the steps call, each the `.#triage` shell's; a stub run calls only what it names.
#[rustfmt::skip]
const TOOLS: &[&str] = &[
    "nix", "nix-store", "setsid", "setpriv", "script", "curl", "cargo", "rustfmt", "cargo-clippy",
    "mold", "node", "esbuild", "tsc", "chromium", "brotli", "typst", "pdftotext", "gitleaks",
    "actionlint", "notmuch", "gpg", "journalctl",
];

fn on_path(env: &Env, tool: &str) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    env.get(OsStr::new("PATH")).is_some_and(|path| {
        std::env::split_paths(path).any(|dir| {
            std::fs::metadata(dir.join(tool))
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
    })
}

/// A variable the run reads once and hands no step.
fn taken(env: &mut Env, name: &str) -> String {
    env.remove(OsStr::new(name))
        .map(|v| v.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// How the run is asked to run, read once from the variables the run hands no step.
fn settings(env: &mut Env) -> Result<Settings, Error> {
    let sharing = match taken(env, "SUZATARY_GATE_SERIAL").as_str() {
        "" => Sharing::Weighted,
        "1" => Sharing::Serial,
        other => {
            return Err(Error::Usage(format!(
                "SUZATARY_GATE_SERIAL is 1 or unset, not {other}"
            )));
        }
    };
    let builds = match taken(env, "SUZATARY_GATE_BUILDS").as_str() {
        "" => Builds::Here,
        "cache" => Builds::Cache,
        other => {
            return Err(Error::Usage(format!(
                "SUZATARY_GATE_BUILDS is cache or unset, not {other}"
            )));
        }
    };
    let wasm = env
        .get(OsStr::new("SUZATARY_WASM"))
        .map_or_else(|| "optimised".into(), |v| v.to_string_lossy().into_owned());
    if !["optimised", "development"].contains(&wasm.as_str()) {
        return Err(Error::Usage(format!(
            "SUZATARY_WASM is optimised or development, not {wasm}"
        )));
    }
    let program = match env.get(OsStr::new("SUZATARY_GATE_RUN")) {
        Some(stub) if !stub.is_empty() => Program::Stub(PathBuf::from(stub)),
        Some(_) | None => Program::Shell,
    };
    Ok(Settings {
        sharing,
        builds,
        program,
    })
}

/// The gate's lock, held while the run lives, or why the gate does not start: a tool the steps
/// call is not on PATH, or another gate runs in this checkout.
fn start(env: &Env, program: &Program) -> Result<Result<Lock, String>, Error> {
    let tools: Vec<&str> = match program {
        Program::Shell => ["git", "flock"].iter().chain(TOOLS).copied().collect(),
        Program::Stub(_) => vec!["git", "flock"],
    };
    if let Some(tool) = tools.iter().find(|t| !on_path(env, t)) {
        return Ok(Err(format!(
            "merge-gate.sh: {tool} is not on PATH; the .#triage shell (flake.nix) carries every tool the steps call. Not starting."
        )));
    }
    // One gate per checkout: two would race on the target, web/dist, the generated wire, the roots.
    let lock =
        PathBuf::from(git::out(&["rev-parse", "--absolute-git-dir"])?).join("merge-gate.lock");
    let Some(held) = Lock::attempt(&lock)? else {
        let holder = std::fs::read_to_string(&lock).unwrap_or_default();
        return Ok(Err(format!(
            "merge-gate.sh: another gate runs in this checkout: {}",
            holder.trim_end()
        )));
    };
    let _ = std::fs::write(
        &lock,
        format!("pid {}, started {}\n", std::process::id(), Instant::now()),
    );
    Ok(Ok(held))
}

/// Where a red step's evidence stays, made for this user alone; or why the gate does not start.
fn evidence(env: &Env) -> Result<Result<Evidence, String>, Error> {
    use std::os::unix::fs::PermissionsExt as _;
    let Some(dir) = env
        .get(OsStr::new("SUZATARY_GATE_EVIDENCE"))
        .filter(|d| !d.is_empty())
    else {
        return Ok(Ok(Evidence::Dropped));
    };
    let dir = PathBuf::from(dir);
    let made = std::fs::create_dir_all(&dir)
        .and_then(|()| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)));
    if let Err(e) = made {
        return Ok(Err(format!("merge-gate.sh: {}: {e}", dir.display())));
    }
    let commit = git::out(&["rev-parse", "HEAD"])?;
    Ok(Ok(Evidence::Kept {
        dir,
        head: commit.chars().take(12).collect(),
    }))
}

/// The merge gate's run: every chosen step, each once, even after a failure; 0 green, 1 red, 75
/// when it did not start or gave no verdict.
fn gate(depth: Depth, selection: &Selection) -> Result<u8, Error> {
    let mut env: Env = std::env::vars_os().collect();
    let settings = settings(&mut env)?;
    let held = match start(&env, &settings.program)? {
        Ok(held) => held,
        Err(why) => return Ok(unstarted(&why)),
    };
    let root = std::env::current_dir().map_err(|source| Error::Io {
        path: ".".into(),
        source,
    })?;
    let common = git::common_dir()?;
    if selection.halves().holds(Half::Live) {
        match DataTree::asked(&git::top()?, None) {
            Ok(Some(tree)) => {
                env.insert("SUZATARY_DATA_TREE".into(), tree.root().into());
            }
            Ok(None) => {}
            Err(e) => return Ok(unstarted(&format!("train: {e}"))),
        }
    }
    let scratch = Scratch::new()?;
    let logs = scratch.path();
    let kept_dir = match &settings.program {
        Program::Shell => common.join("gate"),
        Program::Stub(stub) => common.join(format!("gate/other-{}", git::hash_object(stub)?)),
    };
    let evidence = match evidence(&env)? {
        Ok(evidence) => evidence,
        Err(why) => return Ok(unstarted(&why)),
    };
    if let Program::Shell = settings.program {
        env.insert("CARGO_INCREMENTAL".into(), "0".into());
        if let Some(why) = preflight(&root, &common, &env)? {
            return Ok(unstarted(&why));
        }
    }
    let declarations = logs.join("declared");
    std::fs::write(&declarations, declared(&kept_dir, depth, settings.builds)).map_err(
        |source| Error::Io {
            path: declarations,
            source,
        },
    )?;
    let checkout = Checkout::read(&root)?;
    let stub = matches!(settings.program, Program::Stub(_));
    let keys = match keeping(&env, stub)? {
        Keeping::Keeps => match Keys::snapshot(&root, &env, kept_dir) {
            Ok(keys) => Some(keys),
            Err(_) => {
                return Ok(unstarted(
                    "==> could not read HEAD's tree to name the steps' inputs: not starting",
                ));
            }
        },
        Keeping::Not(why) => {
            eprintln!("==> no pass is read or kept: {why}");
            None
        }
    };
    let planner = keys.as_ref().map(|keys| Planner {
        root: &root,
        checkout: &checkout,
        keys,
        reading: match depth {
            Depth::Selective => Reading::Kept,
            Depth::Full | Depth::Nightly => Reading::Full,
        },
        scratch: logs,
    });
    let prepared = prepare(selection, planner.as_ref());
    if let Depth::Full | Depth::Nightly = depth {
        env.insert("SUZATARY_GUARD_FULL".into(), "1".into());
    }
    let run = Run::new(
        (&root, logs),
        settings,
        match depth {
            Depth::Selective | Depth::Full => Stops::Half,
            Depth::Nightly => Stops::Never,
        },
        evidence,
        common.join("merge-gate-heavy.lock"),
        planner,
    );
    let done = halves(&run, selection, &prepared, &env)?;
    if let Some(signal) = run.signalled() {
        return Err(Error::Stopped(signal));
    }
    if let Some(keys) = &keys {
        keep(keys, &env, stub, &done)?;
    }
    let status = report(&root, logs, selection, done, |step| match depth {
        Depth::Nightly => unjudged(step, &checkout),
        Depth::Selective | Depth::Full => Ok(Vec::new()),
    });
    drop(held);
    Ok(status)
}

/// The passes the run made, kept only if the checkout is still the tree their keys named.
fn keep(keys: &Keys, env: &Env, stub: bool, done: &BTreeMap<usize, Done>) -> Result<(), Error> {
    let still = git::out(&["rev-parse", "HEAD"]).is_ok_and(|h| h == keys.head)
        && keeping(env, stub)? == Keeping::Keeps;
    if !still {
        eprintln!("==> the checkout moved during the gate: no pass is kept");
        return Ok(());
    }
    for d in done.values() {
        if let Err(e) = keys.write(&d.made, &d.outputs) {
            eprintln!("==> {e}");
        }
    }
    Ok(())
}

/// The roots of the shell this gate runs in, then room for a cold build; why it does not start.
fn preflight(root: &Path, common: &Path, env: &Env) -> Result<Option<String>, Error> {
    let roots = common.join("gate-roots/environment");
    let rooted = Command::new("bash")
        .args([
            "-c",
            r#". "$1/scripts/nix-out.sh" && root_environment "$2""#,
            "bash",
        ])
        .arg(root)
        .arg(&roots)
        .env_clear()
        .envs(env)
        .status()
        .is_ok_and(|s| s.success());
    if !rooted {
        return Ok(Some(
            "==> could not root the environment this gate runs in, so it collects nothing: not starting".into(),
        ));
    }
    let free = || -> Result<u64, Error> {
        let said = process::out(Command::new("df").args(["--output=avail", "-BG"]).arg(root))?;
        let digits: String = said
            .lines()
            .last()
            .unwrap_or_default()
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        Ok(digits.parse().unwrap_or_default())
    };
    // A cold gate grows the disk by about 10 GB, and a full disk stops the triage pass.
    if free()? < 16 {
        let target = env
            .get(OsStr::new("CARGO_TARGET_DIR"))
            .map_or_else(|| root.join("app/target"), PathBuf::from)
            .join("debug");
        eprintln!(
            "==> {} GB free: clearing {} for a cold build",
            free()?,
            target.display()
        );
        let _ = std::fs::remove_dir_all(&target);
        let left = free()?;
        if left < 12 {
            return Ok(Some(format!(
                "==> only {left} GB free after clearing the debug target: not starting a cold gate that needs 12"
            )));
        }
    }
    Ok(None)
}

/// Each step's plan (`None`: not chosen): decided once before the run, a step kept by web-inputs'
/// outputs as it starts. A partner kept together with a step that runs runs whole again; a unit
/// step runs only its units whose inputs moved.
fn prepare(selection: &Selection, planner: Option<&Planner<'_>>) -> Vec<Option<Prepared>> {
    let mut prepared: Vec<Option<Prepared>> = STEPS
        .iter()
        .map(|step| match (selection.choice(step), planner) {
            (Choice::Skipped(_), _) => None,
            (Choice::Runs, None) => Some(Prepared::Planned(Planned::WHOLE)),
            (Choice::Runs, Some(_)) if step.loads_outputs() => Some(Prepared::Late),
            (Choice::Runs, Some(planner)) => {
                Some(Prepared::Planned(planner.plan(step, &planner.keys.tree)))
            }
        })
        .collect();
    let active: BTreeSet<&str> = STEPS
        .iter()
        .zip(&prepared)
        .filter(|(_, p)| {
            matches!(p, Some(Prepared::Planned(Planned::Runs { keeps, .. })) if !keeps.is_empty())
        })
        .map(|(step, _)| group(step))
        .collect();
    for (step, p) in STEPS.iter().zip(prepared.iter_mut()) {
        if let Some(Prepared::Planned(Planned::Kept { first })) = p
            && !matches!(step.reads, Reads::Units(_))
            && active.contains(group(step))
        {
            *p = Some(Prepared::Planned(Planned::Runs {
                scope: Scope::Whole,
                keeps: vec![Pass::At(first.clone())],
            }));
        }
    }
    prepared
}

/// The steps kept together with `step` by their group's first.
fn group(step: &Step) -> &'static str {
    table::TOGETHER
        .iter()
        .find(|g| g.contains(&step.name))
        .map_or(step.name, |g| g[0])
}

/// The chosen halves run, in order; HUP, INT and TERM stop the run, and the steps' orphans are
/// this process's to reap.
fn halves(
    run: &Run<'_>,
    selection: &Selection,
    prepared: &[Option<Prepared>],
    env: &Env,
) -> Result<BTreeMap<usize, Done>, Error> {
    let io = |source| Error::Io {
        path: "the gate's signals".into(),
        source,
    };
    rustix::process::set_child_subreaper(Some(rustix::process::getpid()))
        .map_err(|e| io(e.into()))?;
    let mut signals = signal_hook::iterator::Signals::new([
        signal_hook::consts::SIGHUP,
        signal_hook::consts::SIGINT,
        signal_hook::consts::SIGTERM,
    ])
    .map_err(io)?;
    let handle = signals.handle();
    Ok(std::thread::scope(|scope| {
        scope.spawn(move || {
            for signal in signals.forever() {
                run.stop(By::Signal(signal));
            }
        });
        let mut done = BTreeMap::new();
        for half in Half::BOTH {
            if selection.halves().holds(half) {
                done.extend(run.half(half, prepared, env).into_iter().map(|d| (d.at, d)));
            }
        }
        handle.close();
        done
    }))
}

/// The report on stderr, a row a step, and for a red one the merges `unjudged` names; the status: 1
/// for a failure, 75 for a build no cache held.
fn report(
    root: &Path,
    logs: &Path,
    selection: &Selection,
    mut done: BTreeMap<usize, Done>,
    unjudged: impl Fn(&str) -> Result<Vec<String>, Error>,
) -> u8 {
    eprintln!();
    let (mut failures, mut missed) = (Vec::new(), Vec::new());
    for (at, step) in STEPS.iter().enumerate() {
        let (outcome, evidence) = match (selection.choice(step), done.remove(&at)) {
            (Choice::Skipped(skip), _) => (Outcome::Skipped(skip, step.half), None),
            (Choice::Runs, Some(d)) => (d.outcome, d.evidence),
            (Choice::Runs, None) => (
                Outcome::Failed {
                    status: Status::Unread,
                    took: 0,
                    of: String::new(),
                },
                None,
            ),
        };
        eprintln!("{}", outcome.row(step.name));
        match outcome {
            Outcome::Failed { .. } => failures.push((step.name, evidence)),
            Outcome::Missed { .. } => missed.push(step.name),
            Outcome::Ok { .. } | Outcome::Kept | Outcome::Skipped(..) | Outcome::Stopped(_) => {}
        }
    }
    eprintln!(
        "halves: {}",
        match selection.halves() {
            Halves::One(Half::Tree) =>
                "tree ran; live skipped (live reads the owner's data tree: --only-live on the box)",
            Halves::One(Half::Live) =>
                "live ran; tree skipped (--no-live, here or on GitHub's runners)",
            Halves::Both => "tree and live ran",
        }
    );
    if !failures.is_empty() {
        // A test run's last lines are its passing tail, so the lines naming a failure come first.
        eprintln!("==> the failing steps' last lines");
        let annotations = Annotations::from_env();
        for (name, evidence) in &failures {
            eprintln!("--- {name}");
            if let Some(evidence) = evidence {
                eprintln!(
                    "its screenshots and servers' output, on this box alone: {}",
                    evidence.display()
                );
            }
            let log = std::fs::read(logs.join(name)).unwrap_or_default();
            let log = String::from_utf8_lossy(&log);
            let lines = last_lines(&log);
            for line in &lines {
                eprintln!("{line}");
            }
            match unjudged(name) {
                Ok(merges) if merges.is_empty() => {}
                Ok(merges) => {
                    eprintln!(
                        "{name} declares that it reads no path these merges change, so a pull request runs it only where another step of its lane needs it. If one of them made it red, that declaration is wrong (app/tooling/src/steps/table.rs, places.rs):"
                    );
                    for merge in merges {
                        eprintln!("    {merge}");
                    }
                }
                Err(e) => eprintln!("the merges {name} was skipped for could not be read: {e}"),
            }
            if let Some(annotations) = &annotations {
                annotations.failed(name, &lines);
            }
        }
    }
    let measured = std::io::stderr()
        .as_fd()
        .try_clone_to_owned()
        .and_then(|err| {
            Command::new(root.join("scripts/size.sh"))
                .current_dir(root)
                .stdout(Stdio::from(err))
                .status()
        })
        .is_ok_and(|s| s.success());
    if !measured {
        eprintln!("size: not measured");
    }
    if let Ok(said) = process::out(Command::new("df").args(["-h", "--output=avail"]).arg(root)) {
        eprintln!(
            "free after the gate: {}",
            said.lines().last().unwrap_or_default().trim_start()
        );
    }
    if !failures.is_empty() {
        1
    } else if missed.is_empty() {
        0
    } else {
        eprintln!(
            "merge-gate.sh: {}: no binary cache held what the publication run should have filled, and this machine builds nothing for a gate on GitHub's runners: no verdict. Let the commit's publication run fill the cache, then gate again.",
            missed.join(" ")
        );
        75
    }
}

/// The merges of the last two days whose change `step` declares it does not read: such a pull
/// request ran it only if another step of its lane read the change. A shallow clone's oldest commit counts as changing every
/// path, so it is never one of them.
fn unjudged(step: &str, checkout: &Checkout) -> Result<Vec<String>, Error> {
    let log = git::out(&[
        "-c",
        "core.quotePath=false",
        "log",
        "--first-parent",
        "-m",
        "--no-renames",
        "--name-only",
        "--since=2.days",
        "--format=%x00%h %s",
    ])?;
    let alone = Selection::of(Halves::Both, vec![step.to_owned()])?;
    Ok(log
        .split('\0')
        .filter_map(|merge| merge.split_once('\n'))
        .filter(|(_, paths)| {
            let changed: Vec<String> = paths
                .lines()
                .filter(|p| !p.is_empty())
                .map(str::to_owned)
                .collect();
            affected(&alone, checkout, &changed).is_empty()
        })
        .map(|(merge, _)| merge.to_owned())
        .collect())
}

/// What the step functions read beside the environment, as bash declarations.
fn declared(kept_dir: &Path, depth: Depth, builds: Builds) -> String {
    let mut out = format!(
        "kept_dir={} nightly={}\n",
        quoted(&kept_dir.to_string_lossy()),
        u8::from(depth == Depth::Nightly)
    );
    out += match builds {
        Builds::Here => "cached=() fetched=()\n",
        Builds::Cache => "cached=(--cached) fetched=(--max-jobs 0)\n",
    };
    out += &map(
        "output_at",
        table::WEB_OUTPUTS
            .iter()
            .map(|o| (o.var, o.entry.to_owned())),
    );
    let builds = |pick: fn(&WebOutput) -> &'static str| {
        let words: Vec<String> = table::WEB_OUTPUTS
            .iter()
            .map(|o| format!("{}={}", o.var, pick(o)))
            .collect();
        words.join(" ")
    };
    out += &map(
        "web_builds",
        [
            ("optimised", builds(|o| o.output)),
            ("development", builds(|o| o.development)),
        ],
    );
    out += &array(
        "live_web_units",
        table::LIVE_WEB_UNITS.iter().map(|u| (*u).to_owned()),
    );
    out + &array(
        "live_scenes",
        table::LIVE_SCENES.iter().map(|u| (*u).to_owned()),
    )
}

/// A word as bash reads it back: single-quoted.
fn quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

fn array(name: &str, words: impl IntoIterator<Item = String>) -> String {
    let words: Vec<String> = words.into_iter().map(|w| quoted(&w)).collect();
    format!("{name}=({})\n", words.join(" "))
}

/// An associative array, each value the words joined by spaces.
fn map<K: AsRef<str>>(name: &str, entries: impl IntoIterator<Item = (K, String)>) -> String {
    let entries: Vec<String> = entries
        .into_iter()
        .map(|(key, value)| format!("[{}]={}", quoted(key.as_ref()), quoted(&value)))
        .collect();
    format!("declare -A {name}=({})\n", entries.join(" "))
}
