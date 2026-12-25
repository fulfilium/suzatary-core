use crate::{Error, plugins, process};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Where a received HUP, INT or TERM goes.
pub(super) enum Signals {
    /// Kept for the next look, which stops the deploy: each signal and whether it came.
    Heeded(Vec<(i32, Arc<AtomicBool>)>),
    /// Dropped: the deploy is ending, and no signal cuts a revert or a restart short.
    Ignored,
}

impl Signals {
    pub(super) fn heeded() -> Result<Signals, Error> {
        use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
        let mut heeded = Vec::new();
        for signal in [SIGHUP, SIGINT, SIGTERM] {
            let came = Arc::new(AtomicBool::new(false));
            signal_hook::flag::register(signal, Arc::clone(&came))
                .map_err(|e| Error::Unrun(format!("the deploy's signals: {e}")))?;
            heeded.push((signal, came));
        }
        Ok(Signals::Heeded(heeded))
    }

    /// The deploy stopped, as a shell's trap stops it, when a signal came since the last look.
    pub(super) fn look(&self) -> Result<(), Error> {
        match self {
            Signals::Heeded(heeded) => {
                match heeded.iter().find(|(_, came)| came.load(Ordering::SeqCst)) {
                    Some((signal, _)) => Err(Error::Stopped(*signal)),
                    None => Ok(()),
                }
            }
            Signals::Ignored => Ok(()),
        }
    }

    /// Drops what came while the units restarted, as the shell's ignored traps dropped it.
    pub(super) fn forget(&self) {
        match self {
            Signals::Heeded(heeded) => {
                for (_, came) in heeded {
                    came.store(false, Ordering::SeqCst);
                }
            }
            Signals::Ignored => {}
        }
    }
}

/// The deploy's commands and its waits, each followed by a look at the signals: each command in
/// the deploy's own process group, so a person's Ctrl-C reaches it, as the shell ran it.
pub(super) struct Host {
    pub(super) signals: Signals,
}

impl Host {
    /// The command's status, its output where the deploy's own goes.
    pub(super) fn run(&self, cmd: &mut Command) -> Result<ExitStatus, Error> {
        let status = process::status(cmd)?;
        self.signals.look()?;
        Ok(status)
    }

    /// The command's status and stdout, without the trailing newlines, as `$(…)` reads it.
    pub(super) fn out(&self, cmd: &mut Command) -> Result<(ExitStatus, String), Error> {
        let out = process::output(cmd.stderr(Stdio::inherit()))?;
        self.signals.look()?;
        let text = String::from_utf8_lossy(&out.stdout);
        Ok((out.status, text.trim_end_matches('\n').to_owned()))
    }

    /// The command's stdout; a failure is the command's, in git's or Nix's words.
    pub(super) fn text(&self, cmd: &mut Command) -> Result<String, Error> {
        let text = process::out(cmd)?;
        self.signals.look()?;
        Ok(text)
    }

    /// The command's stdout, or `refusal` where it fails.
    pub(super) fn ask(
        &self,
        cmd: &mut Command,
        refusal: impl Into<String>,
    ) -> Result<String, Error> {
        match self.out(cmd)? {
            (status, text) if status.success() => Ok(text),
            (_, _) => Err(Error::Said(refusal.into())),
        }
    }

    /// The command's status and what it wrote on stdout and stderr, as one text, as `2>&1` reads it.
    pub(super) fn said(&self, cmd: &mut Command) -> Result<(ExitStatus, String), Error> {
        let said = process::said(cmd)?;
        self.signals.look()?;
        Ok(said)
    }

    /// Whether the command exits 0, refused with `refusal` where it does not.
    pub(super) fn act(&self, cmd: &mut Command, refusal: impl Into<String>) -> Result<(), Error> {
        if self.run(cmd)?.success() {
            Ok(())
        } else {
            Err(Error::Said(refusal.into()))
        }
    }

    /// Sleeps through `sleep(1)`, so a bound counts the seconds slept and a stub clock can run it.
    fn sleep(&self, seconds: u64) -> Result<(), Error> {
        self.run(Command::new("sleep").arg(seconds.to_string()))
            .map(|_| ())
    }
}

impl plugins::Runs for Host {
    fn status(&self, cmd: &mut Command) -> Result<ExitStatus, Error> {
        self.run(cmd)
    }

    fn said(&self, cmd: &mut Command) -> Result<(ExitStatus, String), Error> {
        Host::said(self, cmd)
    }
}

/// A wait: the seconds it slept between its looks, plus the limit of a look that ran it out.
pub(super) struct Wait {
    pub(super) slept: u64,
}

impl Wait {
    pub(super) fn new() -> Wait {
        Wait { slept: 0 }
    }

    /// False once the wait slept `bound` seconds; else it sleeps `interval` and counts it.
    pub(super) fn again(&mut self, host: &Host, bound: u64, interval: u64) -> Result<bool, Error> {
        if self.slept >= bound {
            return Ok(false);
        }
        host.sleep(interval)?;
        self.slept += interval;
        Ok(true)
    }
}

/// `systemctl --user <args>`.
pub(super) fn systemctl(args: &[&str]) -> Command {
    let mut cmd = Command::new("systemctl");
    cmd.arg("--user").args(args);
    cmd
}

/// The path with every link resolved, as `readlink -f` prints it: itself where it resolves to
/// nothing.
pub(super) fn resolved(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}
