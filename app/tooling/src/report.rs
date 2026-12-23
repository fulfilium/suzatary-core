//! The nightly gate's report: one todo on the instance's `[upkeep]` chain, open while the gate is
//! red on master, naming the failing steps, the red scenes and where the logs and the evidence of
//! each red step are kept.

use crate::gate_run::{Train, said};
use crate::oid::Oid;
use crate::{Error, Outcome};
use serde_json::json;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn say(text: &str) {
    eprintln!("train: {text}");
}

impl Train {
    /// The deployed app, or under the guards' seam their stub.
    fn deployed_app(&self) -> Result<PathBuf, Error> {
        #[cfg(feature = "seams")]
        if let Some(bin) = std::env::var_os("SUZATARY_TRAIN_BIN").filter(|v| !v.is_empty()) {
            return Ok(bin.into());
        }
        crate::deployed::app(&self.scripts)
    }

    /// The steps that failed in the red half of `commit` (the half itself where no step row names
    /// one), and the todo's detail: its log, the red scenes and the evidence kept.
    fn detail(&self, commit: &Oid) -> Result<(Vec<String>, String), Error> {
        let log = self.log(commit)?;
        let log = log.strip_prefix(&self.root).unwrap_or(&log);
        let mut red = self.red(commit)?;
        if red.steps.is_empty() {
            red.steps.push("live".into());
        }
        let mut detail = format!("The gate's logs are in {}.", log.display());
        if !red.scenes.is_empty() {
            let named: Vec<String> = red
                .scenes
                .iter()
                .map(|scene| format!("`{scene}`"))
                .collect();
            let _ = write!(detail, " The red scenes: {}.", named.join(", "));
        }
        for step in &red.steps {
            let kept = self
                .state
                .join("logs/evidence")
                .join(format!("{step}-{}", commit.short()));
            if kept.is_dir() {
                let shown = kept.strip_prefix(&self.root).unwrap_or(&kept);
                let _ = write!(
                    detail,
                    " The {step} step's screenshots and servers' output are on the box in `{}`.",
                    shown.display()
                );
            }
        }
        Ok((red.steps, detail))
    }

    /// What the live half of `commit` said, and the upkeep chain's one row of the gate kept true
    /// to it: open with the failing steps while it is red, completed by a green night. The status
    /// the nightly exits with.
    pub(crate) fn report_nightly(&self, commit: &Oid, outcome: Outcome) -> Result<u8, Error> {
        say(&format!("live half: {}", outcome.word()));
        let short = commit.short();
        let (verdict, status) = match outcome {
            Outcome::Green => {
                say(&format!(
                    "the nightly gate's live half passed origin/master {short}"
                ));
                (json!("holds"), 0)
            }
            Outcome::Red => {
                let (steps, detail) = self.detail(commit)?;
                let steps = steps.join(" ");
                say(&format!("red: {steps}"));
                let body = format!("The nightly gate is red on master {short}: {steps}.");
                (json!({"broken": {"body": body, "detail": detail}}), 1)
            }
        };
        // A row for each tree is what `cleared` completes: the gate's condition is one.
        let reading = json!({
            "read": format!("The nightly gate's live half passed origin/master {short}."),
            "said": {"nightly": verdict},
            "cleared": [{"prefix": "nightly", "digits": 8}],
        });
        self.keep(&reading).map_err(|e| {
            said(format!(
                "the nightly gate's row could not be kept ({e}). The logs are in {}/.",
                self.state.join("logs").display()
            ))
        })?;
        Ok(status)
    }

    /// `reading` handed to the deployed app's `todo keep`.
    fn keep(&self, reading: &serde_json::Value) -> Result<(), Error> {
        let mut child = Command::new(self.deployed_app()?)
            .args(["todo", "keep"])
            .stdin(Stdio::piped())
            .stdout(Stdio::from(std::io::stderr()))
            .spawn()
            .map_err(|e| said(format!("the app did not start: {e}")))?;
        let written = child
            .stdin
            .take()
            .map(|mut stdin| stdin.write_all(reading.to_string().as_bytes()));
        let status = child
            .wait()
            .map_err(|e| said(format!("the app did not end: {e}")))?;
        match written {
            Some(Ok(())) if status.success() => Ok(()),
            _ => Err(said(format!("`todo keep` ended with {status} (above)"))),
        }
    }
}
