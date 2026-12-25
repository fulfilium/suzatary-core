//! `train deploy`, which `scripts/deploy.sh` runs: the one commit that moves the user repository's
//! `flake.lock`, which the units run.

mod cache;
mod checks;
mod ending;
mod found;
mod host;
mod journeys;
mod live;
mod merged;
mod moves;
mod pause;
mod revision;
mod roots;
mod served_copy;

use crate::git;
use crate::lock::Lock;
use crate::oid::Oid;
use crate::scratch::Scratch;
use crate::system::{NIXOS_MARKER, System};
use crate::{Error, gate_run::SCRIPTS};
pub(crate) use cache::Fetched;
use clap::{Parser, builder::NonEmptyStringValueParser};
use ending::{Paused, Reached};
use host::{Host, Signals};
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Parser, Clone, PartialEq, Eq, Debug)]
#[command(name = "scripts/deploy.sh")]
pub(crate) struct Asked {
    #[arg(value_parser = commit)]
    rev: Oid,
    #[arg(long)]
    instance: Option<PathBuf>,
    #[arg(long)]
    flake: Option<PathBuf>,
    #[arg(long = "ref", value_parser = NonEmptyStringValueParser::new())]
    branch: Option<String>,
}

fn commit(text: &str) -> Result<Oid, String> {
    Oid::parse(text).map_err(|_| format!("\"{text}\" is not a full 40-character commit id"))
}

impl Asked {
    pub(crate) fn parse(words: &[&str]) -> Result<Asked, Error> {
        Asked::try_parse_from(std::iter::once("scripts/deploy.sh").chain(words.iter().copied()))
            .map_err(|e| Error::Usage(e.to_string()))
    }
}

/// What the deploy reads of its environment, in seconds where it is a bound.
struct Environment {
    /// The publication run filling the binary cache.
    cache_timeout: u64,
    /// Such a run to appear.
    cache_appear: u64,
    /// Between two questions about that run.
    cache_poll: u64,
    /// Between two fetches after the run succeeded.
    fetch_retry: u64,
    /// Those fetches, until the daemon forgets the first miss.
    fetch_bound: u64,
    roots_timeout: u64,
    /// The restarted units to run the new app.
    units_timeout: u64,
    /// The runs under way of another app to end, at each of three looks.
    runs_timeout: u64,
    /// The revert's relink, its own bound so a failed forward wait never shortens it.
    revert_timeout: u64,
    journeys: journeys::Journeys,
    /// Between two looks of a wait.
    interval: u64,
    /// Between two looks at the restarted units.
    units_interval: u64,
    /// Where `/api/about` answers; else the instance's `web.app_url`.
    app_url: Option<String>,
    /// The `owner/name` whose publication runs are asked; else the input's GitHub URL.
    publications: Option<String>,
    /// The box's Linux, which decides the command a refusal names.
    system: System,
    /// The checkout's `scripts/`, whose launcher ran the tool.
    scripts: PathBuf,
}

impl Environment {
    fn read() -> Result<Environment, Error> {
        let given = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
        let seconds = |name: &str, default: u64| match given(name) {
            None => Ok(default),
            Some(text) => text.parse().map_err(|_| {
                Error::Usage(format!("{name} is a number of seconds, not \"{text}\""))
            }),
        };
        let interval = "SUZATARY_DEPLOY_INTERVAL";
        Ok(Environment {
            cache_timeout: seconds("SUZATARY_DEPLOY_CACHE_TIMEOUT", 3600)?,
            cache_appear: seconds("SUZATARY_DEPLOY_CACHE_APPEAR", 120)?,
            cache_poll: seconds("SUZATARY_DEPLOY_CACHE_POLL", 10)?,
            fetch_retry: seconds("SUZATARY_DEPLOY_FETCH_RETRY", 20)?,
            fetch_bound: seconds("SUZATARY_DEPLOY_FETCH_BOUND", 300)?,
            roots_timeout: seconds("SUZATARY_DEPLOY_ROOTS_TIMEOUT", 600)?,
            units_timeout: seconds("SUZATARY_DEPLOY_UNITS_TIMEOUT", 600)?,
            runs_timeout: seconds("SUZATARY_DEPLOY_RUNS_TIMEOUT", 1800)?,
            revert_timeout: seconds("SUZATARY_DEPLOY_REVERT_TIMEOUT", 600)?,
            journeys: journeys::Journeys::parse(given("SUZATARY_DEPLOY_JOURNEYS").as_deref())?,
            interval: seconds(interval, 5)?,
            units_interval: seconds(interval, 3)?,
            app_url: given("SUZATARY_APP_URL"),
            publications: given("SUZATARY_DEPLOY_PUBLICATIONS"),
            system: System::read(Path::new(
                given("SUZATARY_DEPLOY_NIXOS_MARKER")
                    .as_deref()
                    .unwrap_or(NIXOS_MARKER),
            )),
            scripts: given(SCRIPTS).map(PathBuf::from).ok_or_else(|| {
                Error::Usage(format!(
                    "train deploy runs from scripts/deploy.sh, which names its scripts in {SCRIPTS}"
                ))
            })?,
        })
    }
}

/// A deploy under way: what its end acts on.
struct Deploy {
    rev: Oid,
    environment: Environment,
    host: Host,
    scratch: Scratch,
    /// The copy of a carried instance beside the live one, so its relative paths resolve alike.
    beside: Option<Beside>,
    /// The live half's worktree of the deploy's mirror.
    worktree: Option<Worktree>,
    paused: Option<Paused>,
    reached: Reached,
    /// The units restarted onto the new app, in order.
    restarted: Vec<String>,
    /// A paused unit did not start again, or a store's heads were not recorded: the deploy ends
    /// non-zero whatever else it did.
    late: bool,
    /// The deploy's lock, held until it ends.
    held: Option<Lock>,
}

/// Runs the deploy; the status to exit with: 0 live, 1 refused, 128 plus a signal that stopped it.
pub(crate) fn run(asked: &Asked) -> Result<u8, Error> {
    let environment = Environment::read()?;
    let host = Host {
        signals: Signals::heeded()?,
    };
    let e = &environment;
    let journeys = match e.journeys {
        journeys::Journeys::Off => "off".to_owned(),
        journeys::Journeys::Within(bound) => format!("{bound}s"),
    };
    say(format!(
        "bounds: the binary cache {}s, each of three looks for a run of another app {}s, the \
         roots run {}s, the restarted units {}s, the core journeys {journeys}, a revert's relink \
         {}s; the fetch has none",
        e.cache_timeout, e.runs_timeout, e.roots_timeout, e.units_timeout, e.revert_timeout
    ));
    let mut deploy = Deploy {
        rev: asked.rev.clone(),
        scratch: Scratch::new()?,
        environment,
        host,
        beside: None,
        worktree: None,
        paused: None,
        reached: Reached::Checking,
        restarted: Vec::new(),
        late: false,
        held: None,
    };
    let status = match deploy.forward(asked) {
        Ok(()) => 0,
        Err(error) => {
            // A signal ends the deploy with no word of its own, as the shell's trap did.
            if !matches!(error, Error::Stopped(_)) {
                say(&error);
            }
            error.status()
        }
    };
    Ok(deploy.end(status))
}

impl Deploy {
    /// The deploy up to "is live". Every refusal before `move_lock` commits moves nothing; where a
    /// stop after it leaves the user repository is `Reached`. It compiles none of the app: the
    /// builds come from the binary cache `publication.yml` fills. A bound is the seconds a wait
    /// slept between its looks, plus the limit of a look that ran it out.
    fn forward(&mut self, asked: &Asked) -> Result<(), Error> {
        let mut found = self.find(asked)?;
        let revision = self.revision(asked.branch.as_deref(), &found.site.git_dir)?;
        let (checked, about) = self.check(&mut found, &revision)?;
        let moved = self.move_lock(&found, &revision, &checked)?;
        self.go_live(&found, &checked, &about, &moved)
    }

    fn script(&self, name: &str) -> Command {
        Command::new(self.environment.scripts.join(name))
    }

    /// `nix eval` of `attr` of the app a lock file names.
    fn lock_read(&self, lock: &Path, attr: &str) -> Command {
        let mut cmd = Command::new("nix");
        cmd.args(["eval", "--raw", "--file"])
            .arg(self.environment.scripts.join("../nix/app-input.nix"))
            .args(["--argstr", "lock"])
            .arg(lock)
            .arg(attr);
        cmd
    }

    fn short(&self) -> &str {
        self.rev.short()
    }
}

pub(super) fn say(text: impl Display) {
    eprintln!("deploy: {text}");
}

fn refused<T>(text: impl Into<String>) -> Result<T, Error> {
    Err(Error::Said(text.into()))
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> Error {
    let path = path.to_owned();
    move |source| Error::Io { path, source }
}

/// The copy of a carried instance beside the live one, removed when the deploy ends.
struct Beside(PathBuf);

impl Drop for Beside {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The live half's worktree, removed when the deploy ends.
struct Worktree {
    mirror: PathBuf,
    tree: PathBuf,
}

impl Drop for Worktree {
    fn drop(&mut self) {
        let _ = git::at(&self.mirror, &["worktree", "remove", "--force"])
            .arg(&self.tree)
            .stderr(Stdio::null())
            .status();
    }
}

/// The builds rooted under `<roots>/<prefix>`, by name; a profile's generation links (`*-link`)
/// are its profile's, not builds.
fn builds(roots: &Path, prefix: &str) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(roots)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter_map(|name| name.strip_prefix(prefix).map(str::to_owned))
        .filter(|name| !name.ends_with("-link"))
        .collect();
    names.sort();
    names
}

/// Removes every link under `roots` whose name starts with one of `prefixes`.
fn unlink(roots: &Path, prefixes: &[&str]) {
    for entry in std::fs::read_dir(roots).into_iter().flatten().flatten() {
        let name = entry.file_name();
        if prefixes
            .iter()
            .any(|prefix| name.to_string_lossy().starts_with(prefix))
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}
