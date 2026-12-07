//! The nightly gate's report: a red night files one todo on the instance's `[upkeep]` chain,
//! once per tree, naming the failing steps, the red scenes and where the logs and the evidence of
//! each red step are kept.

use crate::gate_run::{Train, said};
use crate::oid::Oid;
use crate::{Error, Half, git, process};
use std::fmt::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const PRIORITY: &str = "55";
const RATIONALE: &str = "A step red on master either let a broken change land or no longer reads the data, and every later train inherits it.";

fn say(text: &str) {
    eprintln!("train: {text}");
}

impl Train {
    /// The deployed app, or under the guards' seam their stub.
    fn deployed_app(&self) -> Result<PathBuf, Error> {
        if let Some(bin) = std::env::var_os("SUZATARY_TRAIN_BIN").filter(|v| !v.is_empty()) {
            return Ok(bin.into());
        }
        let mut find = Command::new(self.scripts.join("app-bin.sh"));
        find.arg("--deployed").stderr(Stdio::inherit());
        let dir = process::out(&mut find).map_err(|_| {
            said("there is no deployed app to read the tree with (scripts/deploy.sh <rev> first).")
        })?;
        Ok(PathBuf::from(dir).join("bin/suzatary"))
    }

    /// The steps that failed in the red `halves` of `commit` (the halves themselves where no
    /// step row names one), and the todo's detail: the logs, the red scenes and the evidence kept.
    fn detail(&self, commit: &Oid, halves: &[Half]) -> Result<(Vec<String>, String), Error> {
        let (mut logs, mut steps, mut scenes) = (Vec::new(), Vec::new(), Vec::new());
        for half in halves {
            logs.extend(self.red_logs(*half, commit)?);
            let red = self.red(*half, commit)?;
            steps.extend(red.steps);
            scenes.extend(red.scenes);
        }
        if steps.is_empty() {
            steps = halves.iter().map(|half| half.name().to_owned()).collect();
        }
        let mut detail = format!("The gate's logs are in {}.", logs.join(" "));
        if !scenes.is_empty() {
            let named: Vec<String> = scenes.iter().map(|scene| format!("`{scene}`")).collect();
            let _ = write!(detail, " The red scenes: {}.", named.join(", "));
        }
        for step in &steps {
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
        Ok((steps, detail))
    }

    /// What `commit`'s halves said; where `reds` name a half, the failing steps of those halves
    /// filed once per tree on the upkeep chain, or on none when the instance names none. The
    /// status the nightly exits with.
    pub(crate) fn report_nightly(&self, commit: &Oid, reds: &[Half]) -> Result<u8, Error> {
        for half in Half::BOTH {
            say(&format!(
                "{} half: {}",
                half.name(),
                self.reading(half, commit)?
            ));
        }
        if reds.is_empty() {
            say(&format!(
                "the nightly gate passed origin/master {}",
                commit.short()
            ));
            return Ok(0);
        }
        let (steps, detail) = self.detail(commit, reds)?;
        let short = commit.short();
        let id = format!(
            "nightly{}",
            git::out(&["rev-parse", "--short=8", &format!("{commit}^{{tree}}")])?
        );
        let steps = steps.join(" ");
        let app = self.deployed_app()?;
        let upkeep = process::out(Command::new(&app).args([
            "instance",
            "get",
            "--or-empty",
            "upkeep.chain",
        ]))
        .map_err(|e| {
            said(format!(
                "the nightly gate is red ({steps}), and its [upkeep] chain could not be read ({e})."
            ))
        })?;
        if upkeep.is_empty() {
            say(&format!(
                "red: {steps}; the instance names no [upkeep] chain, so no todo is filed"
            ));
        } else if process::succeeds(
            Command::new(&app).args(["todo", "show", "--chain", &upkeep, &id]),
            Stdio::null(),
        )? {
            say(&format!(
                "red: {id} already names this tree's failing steps on {upkeep}"
            ));
        } else {
            let body = format!("The nightly gate is red on master {short}: {steps}.");
            let filed = Command::new(&app)
                .args([
                    "todo",
                    "add",
                    "--chain",
                    &upkeep,
                    "--actor",
                    "assistant",
                    "--priority",
                    PRIORITY,
                ])
                .args([
                    &id,
                    "--body",
                    &body,
                    "--detail",
                    &detail,
                    "--rationale",
                    RATIONALE,
                ])
                .stdout(Stdio::from(std::io::stderr()))
                .status()
                .map_err(|e| said(format!("the todo naming the red could not be filed: {e}")))?;
            if !filed.success() {
                return Err(said(format!(
                    "the nightly gate is red ({steps}), and the todo naming it could not be filed (above). The logs are in {}/.",
                    self.state.join("logs").display()
                )));
            }
            say(&format!("red: filed todo:{upkeep}/{id} for {steps}"));
        }
        Ok(1)
    }
}
