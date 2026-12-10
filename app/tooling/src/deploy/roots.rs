use super::checks::Checked;
use super::host::{Wait, resolved, systemctl};
use super::{Deploy, builds, refused, say, unlink};
use crate::Error;
use crate::instant::Instant;

/// `suzatary-roots.service`'s last run: the one run that links an app.
pub(super) struct Roots {
    pub(super) run: Run,
    /// How it ended (`success`, `failed`, …), as systemd words it.
    pub(super) result: String,
    pub(super) started: Started,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Run {
    /// Activating, deactivating or reloading: a start now joins it, so it read some other lock.
    UnderWay,
    Ended,
}

/// When the last run started, in microseconds, because a run that began earlier in the second of
/// the commit read the old lock.
pub(super) enum Started {
    Never,
    At { text: String, micros: u64 },
}

impl Started {
    pub(super) fn micros(&self) -> u64 {
        match self {
            Started::Never => 0,
            Started::At { micros, .. } => *micros,
        }
    }
}

impl std::fmt::Display for Started {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Started::Never => Ok(()),
            Started::At { text, .. } => f.write_str(text),
        }
    }
}

/// The properties a read of the unit asks for.
const ASKED: [&str; 11] = [
    "show",
    "suzatary-roots.service",
    "--timestamp=us+utc",
    "-p",
    "LoadState",
    "-p",
    "ActiveState",
    "-p",
    "Result",
    "-p",
    "ExecMainStartTimestamp",
];

impl Roots {
    /// The answer to `systemctl show` of [`ASKED`]; a unit that is not loaded is refused.
    pub(super) fn parse(answer: &str) -> Result<Roots, Error> {
        let (mut run, mut result, mut started) = (Run::Ended, String::new(), Started::Never);
        for line in answer.lines() {
            match line.split_once('=') {
                Some(("LoadState", "loaded")) => {}
                Some(("LoadState", state)) => {
                    return Err(Error::Said(format!(
                        "suzatary-roots.service is {state}, not loaded."
                    )));
                }
                Some(("ActiveState", "activating" | "deactivating" | "reloading")) => {
                    run = Run::UnderWay;
                }
                Some(("Result", ended)) => ended.clone_into(&mut result),
                Some(("ExecMainStartTimestamp", "" | "n/a")) => started = Started::Never,
                Some(("ExecMainStartTimestamp", text)) => {
                    let micros = Instant::parse_systemd(text).map_err(|_| {
                        Error::Said(format!(
                            "could not read suzatary-roots' start time \"{text}\"."
                        ))
                    })?;
                    started = Started::At {
                        text: text.to_owned(),
                        micros,
                    };
                }
                Some(_) | None => {}
            }
        }
        Ok(Roots {
            run,
            result,
            started,
        })
    }
}

impl Deploy {
    fn roots(&self) -> Result<Roots, Error> {
        let answer = self.host.ask(
            &mut systemctl(&ASKED),
            "could not read suzatary-roots.service from systemctl --user.",
        )?;
        Roots::parse(&answer)
    }

    /// Once no roots run is under way, within `bound`: a start while the unit is active is
    /// coalesced into a run that read some other lock.
    pub(super) fn idle(&self, what: &str, bound: u64) -> Result<(), Error> {
        let mut wait = Wait::new();
        while self.roots()?.run == Run::UnderWay {
            say(format!(
                "a suzatary-roots run is under way; waiting for it ({what})"
            ));
            if !wait.again(&self.host, bound, self.environment.interval)? {
                return refused(format!(
                    "a suzatary-roots run was still under way after {bound}s ({what})."
                ));
            }
        }
        Ok(())
    }

    /// The first roots run started at or after `epoch` and ended, within `bound`: its start time,
    /// not its `Result` alone, since a `Result=success` can be left over from the run before.
    pub(super) fn await_run(&self, epoch: u64, bound: u64) -> Result<Option<Roots>, Error> {
        let mut wait = Wait::new();
        loop {
            let roots = self.roots()?;
            if roots.started.micros() >= epoch && roots.run == Run::Ended {
                return Ok(Some(roots));
            }
            if !wait.again(&self.host, bound, self.environment.interval)? {
                return Ok(None);
            }
        }
    }

    /// A roots run started after the commit, finished with success and linking exactly the builds
    /// the deploy made; until then no unit restarts. The run uses the system module's copy of
    /// `app-builds.sh`, which may list another set: a difference is a finding, never a deploy.
    pub(super) fn link(&self, checked: &Checked) -> Result<(), Error> {
        let (short, roots, app) = (self.short(), &checked.roots, &checked.app);
        // The epoch is the commit: a run that started before it read another lock.
        let epoch = now_micros();
        self.idle(
            "a run the write of the lock started",
            self.environment.roots_timeout,
        )?;
        self.host.act(
            &mut systemctl(&["start", "--no-block", "suzatary-roots.service"]),
            format!(
                "the lock names {short} but suzatary-roots would not start; no unit was restarted."
            ),
        )?;
        say("waiting for a suzatary-roots run started after the move to finish");
        let bound = self.environment.roots_timeout;
        let Some(run) = self.await_run(epoch, bound)? else {
            return refused(format!(
                "no suzatary-roots run started after the move finished within {bound}s; no unit \
                 was restarted."
            ));
        };
        if run.result != "success" {
            return refused(format!(
                "the suzatary-roots run started {} ended Result={}; no unit was restarted. See \
                 journalctl --user -u suzatary-roots.",
                run.started, run.result
            ));
        }
        let linked = resolved(&roots.join("app"));
        if linked != *app {
            return refused(format!(
                "the roots run succeeded but links {}, not {}, the app the lock names; no unit \
                 was restarted.",
                linked.display(),
                app.display()
            ));
        }
        let (locked, built) = (builds(roots, "lock-"), builds(roots, "deploy-"));
        if locked != built {
            return refused(format!(
                "the roots run built {}, the deploy {}: an output only one side builds is built \
                 cold; no unit was restarted.",
                locked.join(" "),
                built.join(" ")
            ));
        }
        for name in &built {
            let linked = resolved(&roots.join(format!("lock-{name}")));
            let made = resolved(&roots.join(format!("deploy-{name}")));
            if linked != made {
                return refused(format!(
                    "the roots run linked lock-{name} to {}, not {}, which the deploy built; no \
                     unit was restarted.",
                    linked.display(),
                    made.display()
                ));
            }
        }
        unlink(roots, &["deploy-", "admit-"]);
        say(format!(
            "suzatary-roots run started {} linked {} and exactly the builds the deploy made",
            run.started,
            app.display()
        ));
        Ok(())
    }
}

/// Microseconds since the epoch, as systemd stamps a run's start.
pub(super) fn now_micros() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_micros()).unwrap_or(u64::MAX)
        })
}
