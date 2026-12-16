use super::checks::Checked;
use super::ending::{Reached, record};
use super::found::Found;
use super::host::{Wait, resolved, systemctl};
use super::moves::Moved;
use super::{Deploy, refused, say, unlink};
use crate::Error;
use crate::oid::Oid;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The root a unit's wrapper leaves, naming the app it runs (`nix/services.nix` `resolveApp`).
pub(super) fn unit_root(roots: &Path, unit: &str) -> PathBuf {
    roots.join(format!(
        "{}-app",
        unit.strip_suffix(".service").unwrap_or(unit)
    ))
}

/// Refused where a unit would not restart onto `short`.
fn unrestarted(short: &str, refusing: &[String]) -> Result<(), Error> {
    match refusing.first() {
        None => Ok(()),
        Some(first) => refused(format!(
            "{short} is built and linked, but {} would not restart, so it does not run {short}; \
             see journalctl --user -u {first}.",
            refusing.join(" ")
        )),
    }
}

impl Deploy {
    /// Once the roots run linked the new app: every running unit restarted onto it, each checked
    /// to run it, the stores' heads recorded and the deploy pushed.
    pub(super) fn go_live(
        &mut self,
        found: &Found,
        checked: &Checked,
        about: &str,
        moved: &Moved,
        core: &Oid,
    ) -> Result<(), Error> {
        let way_back = moved.way_back.as_str();
        let (roots, app) = (&found.site.roots, &checked.app);
        self.link(checked)?;
        // The old server, until it restarts, can start a triage run on new mail, and a run started
        // before the link resolved the old app; one started since runs the new app.
        self.drained(
            &found.units,
            checked,
            "after the link, before the units restart",
            "The deploy is reverted.",
        )?;
        let commit = match std::mem::replace(&mut self.reached, Reached::Checking) {
            Reached::Committed { commit, .. } => Some(commit),
            Reached::Checking | Reached::Live { .. } | Reached::Finished => None,
        };
        self.reached = Reached::Live {
            site: found.site.clone(),
            commit,
            way_back: way_back.to_owned(),
        };
        let refusing = self.restart(&found.units)?;
        unrestarted(self.short(), &refusing)?;
        let mut wait = self.about(about, way_back)?;

        // The timers and the watcher start again before any push.
        let watcher = "suzatary-mail-idle.service";
        let paused_watcher = self
            .paused
            .as_ref()
            .is_some_and(|paused| paused.units.iter().any(|unit| unit == watcher));
        let unstarted = self.resume();
        if !unstarted.is_empty() {
            self.late = true;
        }
        // A watcher that did not start roots no app: it is named above, not waited for.
        let mut running = self.restarted.clone();
        if paused_watcher && !unstarted.iter().any(|unit| unit == watcher) {
            running.push(watcher.to_owned());
        }
        let (bound, interval) = (
            self.environment.units_timeout,
            self.environment.units_interval,
        );
        for unit in &running {
            let root = unit_root(roots, unit);
            while resolved(&root) != *app {
                if !wait.again(&self.host, bound, interval)? {
                    return refused(format!(
                        "{unit} restarted but runs {}, not {}, the app the lock names; see \
                         journalctl --user -u {unit}.",
                        resolved(&root).display(),
                        app.display()
                    ));
                }
            }
        }
        for (link, built) in [
            ("app-bin-serving", "lock-bin"),
            ("web-dist-serving", "lock-dist"),
        ] {
            let (serves, built) = (resolved(&roots.join(link)), resolved(&roots.join(built)));
            if serves != built {
                return refused(format!(
                    "suzatary-web answers but serves {}, not {}, the roots run's build.",
                    serves.display(),
                    built.display()
                ));
            }
        }
        self.proven(checked, &found.instance)?;

        // Every store's record of heads, written by the new binary once the units are up: a store
        // with no record lists objects/ at every read until its next hold, and a record an older
        // binary left is made true.
        let recorded = self.host.run(
            Command::new(roots.join("lock-bin/bin/suzatary"))
                .env("SUZATARY_REPO", app)
                .arg("--instance")
                .arg(&found.instance)
                .args(["prodrome", "record"]),
        )?;
        if !recorded.success() {
            say(
                "not every store's heads were recorded (above); run: scripts/app-bin.sh \
                 --deployed prodrome record",
            );
            self.late = true;
        }
        record(&found.site);
        self.log_live(&found.site, &moved.previous, core);
        unlink(roots, &["previous-"]);
        self.reached = Reached::Finished;
        say(format!(
            "{} is live; {} answers 200 from the build the lock names",
            self.short(),
            about
        ));
        if self.late {
            return refused(format!(
                "{} is live, but a paused unit did not start again or a store's heads were not \
                 recorded (above).",
                self.short()
            ));
        }
        Ok(())
    }

    /// Try-restarts every running unit of `units` but the paused ones onto the app roots/app
    /// names; a stopped one stays down. Every unit is tried, so one refusal never leaves the
    /// others on another app; the units that would not restart.
    pub(super) fn restart(&mut self, units: &[String]) -> Result<Vec<String>, Error> {
        let mut refusing = Vec::new();
        for unit in units {
            if self
                .paused
                .as_ref()
                .is_some_and(|paused| paused.units.contains(unit))
            {
                continue;
            }
            let state = self.host.ask(
                &mut systemctl(&["show", "-p", "ActiveState", "--value", unit]),
                format!("could not read {unit} from systemctl --user."),
            )?;
            if !matches!(state.as_str(), "active" | "activating" | "reloading") {
                say(format!(
                    "left {unit} {state}: it reads roots/app when it next starts"
                ));
                continue;
            }
            if self
                .host
                .run(&mut systemctl(&["try-restart", unit]))?
                .success()
            {
                self.restarted.push(unit.clone());
                say(format!("restarted {unit}"));
            } else {
                refusing.push(unit.clone());
            }
        }
        Ok(refusing)
    }

    /// `/api/about` answering 200 within the units' bound; the wait, whose bound the units' links
    /// share.
    fn about(&self, about: &str, way_back: &str) -> Result<Wait, Error> {
        say(format!("waiting for {about}"));
        let bound = self.environment.units_timeout;
        let mut wait = Wait::new();
        loop {
            let (status, code) = self.host.out(Command::new("curl").args([
                "--silent",
                "--output",
                "/dev/null",
                "--write-out",
                "%{http_code}",
                "--max-time",
                "5",
                about,
            ]))?;
            // curl's 28: the look ran out its --max-time.
            if status.code() == Some(28) {
                wait.slept += 5;
            }
            if code == "200" {
                return Ok(wait);
            }
            if !wait.again(&self.host, bound, self.environment.units_interval)? {
                return refused(format!(
                    "{about} did not answer 200 within {bound}s after the restart (last: {code}); \
                     see journalctl --user -u suzatary-web; {way_back}."
                ));
            }
        }
    }
}
