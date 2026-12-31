use super::checks::Checked;
use super::ending::Reached;
use super::{Deploy, io, say};
use crate::Error;
use crate::data_tree::DataTree;
use crate::journeys::{self, BOUND, Bundle, StoresCopy, Verdict, pair};
use crate::steps::table::WEB_OUTPUTS;
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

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
            None => Ok(Journeys::Within(BOUND)),
            Some("off") => Ok(Journeys::Off),
            Some(text) => text.parse().map(Journeys::Within).map_err(|_| {
                Error::Usage(format!(
                    "SUZATARY_DEPLOY_JOURNEYS is a number of seconds or off, not \"{text}\""
                ))
            }),
        }
    }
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

    /// The journeys against the bundle the units serve, over a copy of the stores the served
    /// instance `served` names; an error naming each red journey and its tap, or why none ran. At
    /// nice 19 and idle I/O, since the box serves its owner first.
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
        std::fs::create_dir_all(&dir).map_err(io(&dir))?;
        let copy = StoresCopy::of(&DataTree::parse(served)?, &dir)?;
        say(format!(
            "running the core journeys against {} (at most {bound}s)",
            self.short()
        ));
        let inputs = self.fetched(&checked.app, &dir, started)?;
        let mut env = Command::new("nice");
        env.args(["-n", "19", "ionice", "-c", "3"]).args([
            "nix",
            "develop",
            ".#triage",
            "--command",
            "env",
        ]);
        for (name, _) in std::env::vars_os() {
            if name
                .to_str()
                .is_some_and(|name| crate::verbs::read_by_steps(name) || name.starts_with("E2E_"))
            {
                env.env_remove(name);
            }
        }
        let run = journeys::Journeys {
            copy: &copy,
            bundle: Bundle::Served(checked.roots.join("web-dist-serving")),
            // A page of the app the owner ran until this deploy, as journey 6 deploys under it.
            before: checked.roots.join("previous-dist"),
            checkout: &checked.tree,
            scratch: &dir,
            inputs,
            bound,
        };
        let verdict = run.run(env)?;
        if matches!(verdict, Verdict::OutOfTime { .. }) {
            say("SUZATARY_DEPLOY_JOURNEYS sets the bound");
        }
        say(verdict.report(started.elapsed().as_secs(), bound)?);
        Ok(())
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
