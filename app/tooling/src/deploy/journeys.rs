use super::checks::Checked;
use super::ending::Reached;
use super::served_copy::copy_served;
use super::{Deploy, io, say};
use crate::Error;
use crate::data_tree::DataTree;
use crate::steps::table::WEB_OUTPUTS;
use crate::supervisor::{Event, GRACE, Status, Supervisor};
use rustix::process::Signal;
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

/// Whether a deploy runs the core journeys after the restart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Journeys {
    /// `SUZATARY_DEPLOY_JOURNEYS=off`, for a rehearsal.
    Off,
    /// Within this many seconds; past them the run is out of time, and reverts.
    Within(u64),
}

impl Journeys {
    pub(super) fn parse(given: Option<&str>) -> Result<Journeys, Error> {
        match given {
            None => Ok(Journeys::Within(480)),
            Some("off") => Ok(Journeys::Off),
            Some(text) => text.parse().map(Journeys::Within).map_err(|_| {
                Error::Usage(format!(
                    "SUZATARY_DEPLOY_JOURNEYS is a number of seconds or off, not \"{text}\""
                ))
            }),
        }
    }
}

/// How a run of the journeys ended, read from `web-e2e.sh`'s status and words.
enum Verdict {
    Green {
        journeys: usize,
    },
    /// Each red journey's name and the first line of its failure, which names the tap.
    Red(Vec<String>),
    /// No journey was red, and the run failed or ran none: why.
    Unrun(String),
    /// The bound cut the run with no journey red: it was slow, not broken.
    OutOfTime {
        journeys: usize,
    },
}

enum Alarm {
    Bound,
    Grace,
}

/// What ended the run before `web-e2e.sh` did.
enum Cut {
    Bound,
    Signal(Signal),
}

impl Deploy {
    /// The journeys once the units run the new app. Where they are red, the deploy's end reverts
    /// it and restarts the units onto the previous app.
    pub(super) fn proven(&mut self, checked: &Checked, served: &Path) -> Result<(), Error> {
        let red = match self.journeys(checked, served) {
            Ok(()) => return Ok(()),
            Err(stopped @ Error::Stopped(_)) => return Err(stopped),
            Err(red) => red,
        };
        if let Reached::Live { commit: None, .. } = self.reached {
            say(format!(
                "the lock named {} before this deploy: there is no earlier revision to go back to",
                self.short()
            ));
        }
        self.reached = std::mem::replace(&mut self.reached, Reached::Finished).red();
        Err(red)
    }

    /// `web/e2e/journeys.test.ts` against the bundle the units serve, over a copy of the stores the
    /// served instance `served` names; an error naming each red journey and its tap, or why none
    /// ran. At nice 19 and idle I/O, since the box serves its owner first. The server is the app's
    /// `.#suzatary-fixture` over a scratch store on a loopback port: the units' `.#suzatary`
    /// refuses a loopback tab at its door and compiles neither the scripted model nor the build
    /// file the journeys need, and adding them would add a write path.
    fn journeys(&self, checked: &Checked, served: &Path) -> Result<(), Error> {
        let bound = match self.environment.journeys {
            Journeys::Off => {
                say("the core journeys are off (SUZATARY_DEPLOY_JOURNEYS=off)");
                return Ok(());
            }
            Journeys::Within(bound) => bound,
        };
        let started = Instant::now();
        let dir = self.scratch.path().join("journeys");
        for made in ["tmp", "state"] {
            std::fs::create_dir_all(dir.join(made)).map_err(io(&dir))?;
        }
        let copy = dir.join("copy");
        copy_served(&DataTree::parse(served)?, &copy)?;
        say(format!(
            "running the core journeys against {} (at most {bound}s)",
            self.short()
        ));
        let fetched = self.fetched(&checked.app, &dir, started)?;
        // The tree's own build is the live half's; the journeys read the bundle the units serve,
        // copied after the generated sources, which `web-e2e.sh` refuses when newer.
        let dist = checked.tree.join("web/dist");
        match std::fs::remove_dir_all(&dist) {
            Err(source) if source.kind() != std::io::ErrorKind::NotFound => {
                return Err(Error::Io { path: dist, source });
            }
            Err(_) | Ok(()) => {}
        }

        let mut run = Command::new("nice");
        run.args(["-n", "19", "ionice", "-c", "3"])
            .args(["nix", "develop", ".#triage", "--command"])
            .args(["env", "-u", "XDG_RUNTIME_DIR", "-u", "SUZATARY_E2E_SHOTS"])
            .arg(pair("TMPDIR", &dir.join("tmp")))
            .arg(pair("XDG_STATE_HOME", &dir.join("state")))
            .arg(pair("SUZATARY_E2E_COPY", &copy))
            // A page of the app the owner ran until this deploy, as journey 6 deploys under it.
            .arg(pair(
                "SUZATARY_E2E_BEFORE",
                &checked.roots.join("previous-dist"),
            ))
            .arg("SUZATARY_E2E_FIXTURES=proposed before copy")
            .args(&fetched)
            .args(["bash", "-c"])
            .arg(
                r#"root="$PWD" && . scripts/web-inputs.sh &&
                cp -rL --no-preserve=mode "$1" web/dist && exec scripts/web-e2e.sh journeys"#,
            )
            .arg("journeys")
            .arg(checked.roots.join("web-dist-serving"))
            .current_dir(&checked.tree);
        for (name, _) in std::env::vars_os() {
            if name
                .to_str()
                .is_some_and(|name| crate::verbs::read_by_steps(name) || name.starts_with("E2E_"))
            {
                run.env_remove(name);
            }
        }
        let log = dir.join("journeys.log");
        let (status, cut) = bounded(run, &log, bound)?;
        let said = std::fs::read_to_string(&log).map_err(io(&log))?;
        let verdict = match cut {
            Some(Cut::Signal(signal)) => return Err(Error::Stopped(signal.as_raw())),
            Some(Cut::Bound) => match tally(&said) {
                (_, red) if !red.is_empty() => Verdict::Red(red),
                (green, _) => Verdict::OutOfTime { journeys: green },
            },
            None => read(status, &said),
        };
        match verdict {
            Verdict::Green { journeys } => {
                say(format!(
                    "journeys-live: green {journeys} journeys {}s",
                    started.elapsed().as_secs()
                ));
                Ok(())
            }
            Verdict::Red(journeys) => Err(red(started, journeys.join("\n  "))),
            Verdict::Unrun(why) => Err(red(started, why)),
            Verdict::OutOfTime { journeys } => Err(Error::Said(format!(
                "journeys-live: out of time after {}s, {journeys} journeys green, 0 failed \
                 (the bound is {bound}s, SUZATARY_DEPLOY_JOURNEYS)",
                started.elapsed().as_secs()
            ))),
        }
    }

    /// The fixture and each web input, `VAR=path` as `web-e2e.sh` and `web-inputs.sh` read them,
    /// from the binary cache, which `publication.yml` fills with each from the app's tree.
    fn fetched(&self, app: &Path, dir: &Path, started: Instant) -> Result<Vec<OsString>, Error> {
        let mut fetched = Vec::new();
        for (var, output) in std::iter::once(("SUZATARY_FIXTURE", "suzatary-fixture"))
            .chain(WEB_OUTPUTS.iter().map(|o| (o.var, o.output)))
        {
            let mut build = Command::new("nix");
            build
                .args(["build", "--max-jobs", "0", "--print-out-paths"])
                .arg("--out-link")
                .arg(dir.join(output))
                .arg(format!("{}#{output}", app.display()));
            match self.host.out(&mut build)? {
                (status, path) if status.success() => fetched.push(pair(var, Path::new(&path))),
                (_, _) => {
                    return Err(red(
                        started,
                        format!(
                            "the binary cache holds no .#{output} of {} (nix's words above)",
                            self.short()
                        ),
                    ));
                }
            }
        }
        Ok(fetched)
    }
}

fn red(started: Instant, why: impl std::fmt::Display) -> Error {
    Error::Said(format!(
        "journeys-live: red after {}s: {why}",
        started.elapsed().as_secs()
    ))
}

/// `name=path`, an argument of `env`.
fn pair(name: &str, path: &Path) -> OsString {
    let mut pair = OsString::from(name);
    pair.push("=");
    pair.push(path);
    pair
}

/// Runs `cmd` as a group of its own, its words in `log` and on stderr, TERM sent to the group past
/// `bound` seconds or at a signal, and KILL `GRACE` after that; its status and what cut it.
fn bounded(cmd: Command, log: &Path, bound: u64) -> Result<(Status, Option<Cut>), Error> {
    let mut runner: Supervisor<(), Alarm> =
        Supervisor::new().map_err(|e| Error::Unrun(format!("the journeys' runner: {e}")))?;
    let child = runner.start((), cmd, log.to_owned());
    runner.wake(Duration::from_secs(bound), Alarm::Bound);
    let mut cut = None;
    loop {
        let signal = match runner.recv() {
            Event::Exited { status, .. } => return Ok((status, cut)),
            Event::Woke(Alarm::Grace) => Signal::KILL,
            Event::Woke(Alarm::Bound) => {
                cut = Some(Cut::Bound);
                Signal::TERM
            }
            Event::Signal(signal) => {
                cut = Some(Cut::Signal(signal));
                Signal::TERM
            }
        };
        if signal == Signal::TERM {
            runner.wake(GRACE, Alarm::Grace);
        }
        if let Some(child) = child {
            child.signal(signal);
        }
    }
}

/// The verdict `web-e2e.sh` gave, from its status and the lines of node's spec reporter that its
/// durations also read: `✔ journeys: <name> (<ms>ms)` per green journey, and `✖ journeys: …` per
/// red one, which the summary at the end repeats with its failure's first line indented below.
fn read(status: Status, said: &str) -> Verdict {
    let (green, red) = tally(said);
    match (status, red.is_empty(), green) {
        (_, false, _) => Verdict::Red(red),
        (Status::Read(0), true, journeys @ 1..) => Verdict::Green { journeys },
        (Status::Read(code), true, journeys) => Verdict::Unrun(format!(
            "scripts/web-e2e.sh exited {code} with {journeys} journeys green and none red (its \
             words above)"
        )),
        (Status::Unread, true, _) => {
            Verdict::Unrun("scripts/web-e2e.sh did not start or was not reaped".into())
        }
    }
}

/// How many journeys were green and each red one, as `read` names them.
fn tally(said: &str) -> (usize, Vec<String>) {
    let lines: Vec<&str> = said.lines().collect();
    let name = |line: &str| {
        line.rsplit_once(" (")
            .filter(|(_, ms)| ms.ends_with("ms)"))
            .map_or(line, |(name, _)| name)
            .to_owned()
    };
    let mut green: Vec<String> = Vec::new();
    let mut red: Vec<(String, Option<&str>)> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if let Some(journey) = line.strip_prefix("✔ journeys: ").map(name)
            && !green.contains(&journey)
        {
            green.push(journey);
        }
        if let Some(journey) = line.strip_prefix("✖ journeys: ").map(name) {
            let failure = lines
                .get(at + 1)
                .filter(|next| next.starts_with("  "))
                .map(|next| next.trim());
            match red.iter_mut().find(|(known, _)| *known == journey) {
                Some((_, words)) => *words = words.or(failure),
                None => red.push((journey, failure)),
            }
        }
    }
    let red: Vec<String> = red
        .into_iter()
        .map(|(journey, failure)| format!("{journey}: {}", failure.unwrap_or("(words above)")))
        .collect();
    (green.len(), red)
}
