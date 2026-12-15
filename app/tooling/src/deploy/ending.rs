use super::found::Site;
use super::host::{Signals, git, resolved, systemctl};
use super::moves::{Move, commit_at};
use super::roots::now_micros;
use super::{Deploy, say};
use crate::Error;
use crate::oid::Oid;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// How far the deploy got, which decides what a stop leaves.
pub(super) enum Reached {
    /// Nothing committed (every refusal before the commit, or a lock that named the rev
    /// already): nothing moved, and a stop reverts nothing.
    Checking,
    /// The lock moved, and no unit restarted or the journeys were red against those that did: a
    /// stop reverts the commit, relinks the old app and restarts onto it the units that ran the
    /// new one.
    Committed {
        site: Site,
        commit: Commit,
    },
    /// The units restarted onto the new app: a stop keeps the deploy, pushes it, and says how to
    /// finish or go back.
    Live {
        site: Site,
        commit: Option<Commit>,
        way_back: String,
    },
    Finished,
}

impl Reached {
    /// Where red journeys leave a deploy whose units run the new app: its commit to revert, or
    /// nothing to go back to when the lock named the rev before.
    pub(super) fn red(self) -> Reached {
        match self {
            Reached::Live {
                site,
                commit: Some(commit),
                ..
            } => Reached::Committed { site, commit },
            Reached::Live { commit: None, .. } => Reached::Finished,
            other @ (Reached::Checking | Reached::Committed { .. } | Reached::Finished) => other,
        }
    }
}

/// The "Deploy" commit and what it moved.
pub(super) struct Commit {
    pub(super) deployed: Oid,
    pub(super) moves: Vec<Move>,
}

/// The timers and the watcher the deploy stopped, started again when it ends.
pub(super) struct Paused {
    pub(super) units: Vec<String>,
    pub(super) since: std::time::Instant,
}

impl Deploy {
    /// Ends the deploy that stopped with `status` where it reached: its files removed, its commit
    /// reverted or kept, the paused units started; the status to exit with. No signal cuts it short.
    pub(super) fn end(mut self, status: u8) -> u8 {
        self.host.signals = Signals::Ignored;
        self.beside = None;
        self.worktree = None;
        match std::mem::replace(&mut self.reached, Reached::Finished) {
            Reached::Checking | Reached::Finished => {}
            Reached::Committed { site, commit } => self.revert(&site, &commit),
            Reached::Live {
                site,
                commit,
                way_back,
            } => {
                if !self.resume().is_empty() {
                    self.late = true;
                }
                if commit.is_some() {
                    record(&site);
                }
                let restarted = if self.restarted.is_empty() {
                    "no unit".to_owned()
                } else {
                    self.restarted.join(" ")
                };
                say(format!(
                    "{restarted} restarted onto {}, but the deploy stopped before it was checked; \
                     re-run scripts/deploy.sh {} to finish the about-check, or {way_back}",
                    self.rev.short(),
                    self.rev
                ));
            }
        }
        if !self.resume().is_empty() {
            self.late = true;
        }
        if self.late { 1 } else { status }
    }

    /// The commit undone in one of its own, the roots unit stopped first, since a run still
    /// building the new rev would link it when it ends; the units that ran it restarted onto the
    /// previous app; the record pushed whatever the relink did.
    fn revert(&mut self, site: &Site, commit: &Commit) {
        let short = self.rev.short().to_owned();
        let ran_it = std::mem::take(&mut self.restarted);
        if !ran(&mut systemctl(&["stop", "suzatary-roots.service"])) {
            say(format!(
                "could not stop suzatary-roots; a run of {short} may still link it"
            ));
        }
        let held = locked(&site.git_dir.join("suzatary-push.lock"));
        if held.is_err() {
            say("could not take the push lock; reverting without it");
        }
        let paths: Vec<&str> = commit.moves.iter().map(|m| m.path.as_str()).collect();
        let blobs: Option<Vec<Oid>> = paths
            .iter()
            .map(|path| {
                let at = format!("{}^:{path}", commit.deployed);
                let out = git(&site.user, &["rev-parse", &at]).output().ok()?;
                Oid::parse(String::from_utf8_lossy(&out.stdout).trim()).ok()
            })
            .collect();
        let subject = format!("Revert \"Deploy {}\"", self.rev);
        let why = if ran_it.is_empty() {
            "The units never ran it: the deploy stopped before restarting them."
        } else {
            "The units ran it and its core journeys were red: they run the previous app again."
        };
        let message = ["-m", &subject, "-m", why];
        let reverted = blobs.is_some_and(|blobs| commit_at(&site.user, &paths, &blobs, &message));
        if reverted {
            if !ran(&mut git(
                &site.user,
                &[&["checkout", "HEAD", "--"][..], &paths].concat(),
            )) {
                say(format!(
                    "could not check {} out into {}; they are the revert's in HEAD",
                    paths.join(" "),
                    site.user.display()
                ));
            }
            say(format!("reverted the deploy of {short} in a new commit"));
        } else {
            say("the revert would not commit; see git's message above");
        }
        drop(held);
        match self.relink(site) {
            Ok(()) if ran_it.is_empty() => {
                say("roots/app is the previous app again, and every unit still runs it");
            }
            Ok(()) => {
                say("roots/app is the previous app again");
                match self.restart(&ran_it) {
                    Ok(refusing) if refusing.is_empty() => {}
                    Ok(refusing) => {
                        let named = refusing.join(" ");
                        say(format!(
                            "{named} would not restart and still run {short}; run: systemctl \
                             --user restart {named}"
                        ));
                        self.late = true;
                    }
                    Err(error) => {
                        say(&error);
                        self.late = true;
                    }
                }
            }
            Err(error) => {
                say(&error);
                say("no run relinked the previous app; see journalctl --user -u suzatary-roots");
            }
        }
        if !self.resume().is_empty() {
            self.late = true;
        }
        record(site);
    }

    /// A roots run, within the revert's own bound, that links the app the reverted lock names.
    fn relink(&self, site: &Site) -> Result<(), Error> {
        let bound = self.environment.revert_timeout;
        let previous = PathBuf::from(
            self.host
                .text(&mut self.lock_read(&site.user.join("flake.lock"), "source.outPath"))?,
        );
        let epoch = now_micros();
        self.idle("the revert's run", bound)?;
        ran(&mut systemctl(&[
            "start",
            "--no-block",
            "suzatary-roots.service",
        ]));
        let Some(run) = self.await_run(epoch, bound)? else {
            return Err(Error::Said(format!(
                "no suzatary-roots run started after the revert finished within {bound}s."
            )));
        };
        let linked = resolved(&site.roots.join("app"));
        if run.result != "success" || linked != previous {
            return Err(Error::Said(format!(
                "the revert's run ended Result={} and roots/app is {}, not {}.",
                run.result,
                linked.display(),
                previous.display()
            )));
        }
        Ok(())
    }

    /// Starts every paused unit, each tried whatever the others did; the units not running again,
    /// each named with how to start it.
    pub(super) fn resume(&mut self) -> Vec<String> {
        let Some(paused) = self.paused.take() else {
            return Vec::new();
        };
        for unit in &paused.units {
            ran(&mut systemctl(&["start", unit]));
        }
        let mut unstarted = Vec::new();
        for unit in &paused.units {
            let state = systemctl(&["show", "-p", "ActiveState", "--value", unit])
                .stderr(Stdio::null())
                .output()
                .ok()
                .filter(|out| out.status.success())
                .map_or_else(
                    || "unknown".to_owned(),
                    |out| String::from_utf8_lossy(&out.stdout).trim_end().to_owned(),
                );
            say(format!("{unit} is {state}"));
            if state != "active" && state != "activating" {
                unstarted.push(unit.clone());
            }
        }
        say(format!(
            "{} were paused for {}s",
            paused.units.join(" "),
            paused.since.elapsed().as_secs()
        ));
        self.host.signals.forget();
        if !unstarted.is_empty() {
            let named = unstarted.join(" ");
            say(format!(
                "{named} did not start again; run: systemctl --user start {named}"
            ));
        }
        unstarted
    }
}

/// Pushes the user repository under the push lock; a push that fails is said, with its command.
pub(super) fn record(site: &Site) {
    let pushed = locked(&site.git_dir.join("suzatary-push.lock"))
        .is_ok_and(|_held| ran(&mut git(&site.user, &["push", "--quiet"])));
    if !pushed {
        say(format!(
            "the user repository would not push; run: git -C {} push",
            site.user.display()
        ));
    }
}

/// The lock at `path`, once no other holder has it, as `flock` takes it.
pub(super) fn locked(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    let file = std::fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)?;
    file.lock()?;
    Ok(file)
}

/// Whether the command ran and exited 0, its output where the deploy's goes.
fn ran(cmd: &mut Command) -> bool {
    cmd.status().is_ok_and(|status| status.success())
}
