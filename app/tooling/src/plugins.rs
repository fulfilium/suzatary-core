//! Whether an app loads the plugins an instance pins: one question with two callers, the deploy
//! of a revision and the release of a head. It fetches the pinned bundles from the binary cache
//! and builds none, then has the app hold each to its pin and to the host's laws over its tapes.

use crate::{Error, process};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

/// How a caller runs the question's commands: the deploy also looks for a signal after each.
pub(crate) trait Runs {
    fn status(&self, cmd: &mut Command) -> Result<ExitStatus, Error>;
    fn said(&self, cmd: &mut Command) -> Result<(ExitStatus, String), Error>;
}

/// Commands run as they are.
pub(crate) struct Plain;

impl Runs for Plain {
    fn status(&self, cmd: &mut Command) -> Result<ExitStatus, Error> {
        process::status(cmd)
    }

    fn said(&self, cmd: &mut Command) -> Result<(ExitStatus, String), Error> {
        process::said(cmd)
    }
}

/// What is asked, of which app, about which instance.
pub(crate) struct Question<'a> {
    /// `scripts/plugin-bundles.sh`, as the caller runs its scripts.
    pub(crate) bundles: Command,
    /// The app's source tree.
    pub(crate) app: &'a Path,
    /// The app's `suzatary`.
    pub(crate) bin: &'a Path,
    /// The instance file; `None` for the one the environment names.
    pub(crate) instance: Option<&'a Path>,
    /// The app's own components.
    pub(crate) components: &'a Path,
    /// The prefix the fetched bundles are linked under.
    pub(crate) fetched: &'a Path,
    /// The prefix of the running release's links.
    pub(crate) live: &'a Path,
    /// Where an instance with re-pinned components is written.
    pub(crate) repin_to: &'a Path,
}

/// The app's answer. The caller says what a refusal stops.
pub(crate) enum Answer {
    /// A bundle the instance names is in no cache, or could not be fetched (its words above).
    Unfetched,
    /// The app refuses a bundle, in these words.
    Refused(String),
    Admitted {
        said: String,
        /// The instance with the components that alone were built again, where there are any.
        repinned: Option<PathBuf>,
    },
}

pub(crate) fn ask(runs: &impl Runs, question: Question<'_>) -> Result<Answer, Error> {
    let Question {
        mut bundles,
        app,
        bin,
        instance,
        components,
        fetched,
        live,
        repin_to,
    } = question;
    bundles.env("SUZATARY_REPO", app).arg(bin).arg(fetched);
    if let Some(instance) = instance {
        bundles.arg(instance);
    }
    if !runs.status(&mut bundles)?.success() {
        return Ok(Answer::Unfetched);
    }
    let mut admit = Command::new(bin);
    admit.env("SUZATARY_REPO", app);
    if let Some(instance) = instance {
        admit.arg("--instance").arg(instance);
    }
    admit
        .args(["plugin", "admit", "--components"])
        .arg(components)
        .arg("--fetched")
        .arg(fetched)
        .arg("--live")
        .arg(live)
        .arg("--repin-to")
        .arg(repin_to);
    let (status, said) = runs.said(&mut admit)?;
    if !status.success() {
        return Ok(Answer::Refused(said));
    }
    let repinned = std::fs::metadata(repin_to)
        .is_ok_and(|file| file.len() > 0)
        .then(|| repin_to.to_path_buf());
    Ok(Answer::Admitted { said, repinned })
}
