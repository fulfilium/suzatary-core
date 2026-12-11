use super::checks::Checked;
use super::ending::Paused;
use super::host::{Wait, resolved, systemctl};
use super::{Deploy, refused, say};
use crate::Error;
use std::path::Path;

impl Deploy {
    /// NO RUN OF ONE APP OVERLAPS A UNIT OF THE OTHER: a store library before `85e5083` writes a
    /// store without moving the mark of its last hold, which a handle of a later one that has
    /// read the store trusts, so such a reader would read none of the write until the next one.
    /// Waits first, so nothing is stopped for a wait that cannot end; stops every timer and the
    /// mail watcher (which starts the triage); then looks once more, since the old watcher or a
    /// timer can start a run between the wait's end and the stop.
    pub(super) fn pause(&mut self, units: &[String], checked: &Checked) -> Result<(), Error> {
        self.drained(
            units,
            checked,
            "before the move",
            "Nothing moved, and nothing was stopped.",
        )?;
        let timers = self.host.ask(
            &mut systemctl(&[
                "list-units",
                "--type=timer",
                "--state=active",
                "--plain",
                "--no-legend",
                "suzatary-*.timer",
            ]),
            "could not list the timers from systemctl --user. Nothing moved.",
        )?;
        let mut stopping: Vec<String> = timers
            .lines()
            .filter_map(|line| line.split_whitespace().next())
            .map(str::to_owned)
            .collect();
        let watcher = "suzatary-mail-idle.service";
        let state = self.host.ask(
            &mut systemctl(&["show", "-p", "ActiveState", "--value", watcher]),
            "could not read suzatary-mail-idle from systemctl --user. Nothing moved.",
        )?;
        if state == "active" || state == "activating" {
            stopping.push(watcher.to_owned());
        }
        if stopping.is_empty() {
            return Ok(());
        }
        let named = stopping.join(" ");
        let stop: Vec<&str> = std::iter::once("stop")
            .chain(stopping.iter().map(String::as_str))
            .collect();
        let mut stop = systemctl(&stop);
        self.paused = Some(Paused {
            units: stopping,
            since: std::time::Instant::now(),
        });
        self.host
            .act(&mut stop, format!("could not stop {named}. Nothing moved."))?;
        say(format!(
            "paused {named} until the deploy ends; if it is killed, run: systemctl --user start \
             {named}"
        ));
        self.drained(
            units,
            checked,
            "after the stop",
            "Nothing moved; the paused units start again.",
        )?;
        self.migrated(checked)
    }

    /// Once no run of another app is under way, within the bound; else the deploy ends, saying
    /// `then`. The nightly gate's binary is its checkout's, so it is waited for by name.
    pub(super) fn drained(
        &self,
        units: &[String],
        checked: &Checked,
        when: &str,
        then: &str,
    ) -> Result<(), Error> {
        let bound = self.environment.runs_timeout;
        let mut wait = Wait::new();
        loop {
            let listed = self.host.ask(
                &mut systemctl(&[
                    "list-units",
                    "--type=service",
                    "--state=activating,active,deactivating",
                    "--plain",
                    "--no-legend",
                    "suzatary-*.service",
                ]),
                "could not list the running units from systemctl --user. Nothing moved.",
            )?;
            let others: Vec<&str> = listed
                .lines()
                .filter_map(|line| line.split_whitespace().next())
                .filter(|unit| {
                    *unit != "suzatary-roots.service" && !units.iter().any(|app| app == unit)
                })
                .filter(|unit| {
                    *unit == "suzatary-nightly-gate.service"
                        || other_app(&checked.roots, unit, &checked.app)
                })
                .collect();
            let Some(first) = others.first() else {
                return Ok(());
            };
            say(format!(
                "waiting for {}, a run of another app, to end {when}",
                others.join(" ")
            ));
            if !wait.again(&self.host, bound, self.environment.interval)? {
                return refused(format!(
                    "{first} still ran after {bound}s {when}: let it end (journalctl --user -u \
                     {first}) or stop it (systemctl --user stop {first}), then run \
                     scripts/deploy.sh {} again. {then}",
                    self.rev
                ));
            }
        }
    }
}

/// Whether `unit` runs an app other than `app`, by the root its wrapper leaves.
fn other_app(roots: &Path, unit: &str, app: &Path) -> bool {
    let root = super::live::unit_root(roots, unit);
    root.exists() && resolved(&root) != app
}
