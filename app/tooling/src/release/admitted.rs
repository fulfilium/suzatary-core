//! The head a release cuts, admitted: the binary cache holds its builds, and its app loads every
//! plugin the instance pins. Only [`head`] makes an [`AdmittedHead`], so no release commit and no
//! tag is written on a head nobody asked.

use super::say;
use crate::deploy::Fetched;
use crate::gate_run::said;
use crate::oid::Oid;
use crate::plugins::{self, Answer, Plain, Question};
use crate::{Error, deployed, process};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub(super) struct AdmittedHead {
    rev: Oid,
    bin: PathBuf,
}

impl AdmittedHead {
    pub(super) fn rev(&self) -> &Oid {
        &self.rev
    }

    /// The head's own `suzatary`, which cuts its release.
    pub(super) fn bin(&self) -> &Path {
        &self.bin
    }
}

/// `rev` admitted, its builds fetched under `scratch`. `slug` is the repository that publishes
/// them.
pub(super) fn head(
    scripts: &Path,
    slug: &str,
    rev: &Oid,
    scratch: &Path,
) -> Result<AdmittedHead, Error> {
    let roots = deployed::roots().ok_or_else(|| said("neither SUZATARY_ROOTS nor HOME is set"))?;
    let short = rev.short();
    let mut tree = Command::new(scripts.join("public-tree.sh"));
    tree.arg("--store").arg(rev.to_string());
    let tree = PathBuf::from(process::out(tree.stderr(Stdio::inherit()))?);
    let at = |name: &str| scratch.join(format!("head-{name}"));
    let mut builds = Command::new(scripts.join("app-builds.sh"));
    builds.arg("--cached").arg(&tree).arg(at(""));
    match Fetched::of(process::status(&mut builds)?) {
        Fetched::Held => {}
        Fetched::Missed => {
            return Err(said(format!(
                "no cache holds every build of {short}, so whether it loads the pinned plugins \
                 cannot be asked. Wait for its publication run to succeed, or start one (gh \
                 workflow run publication.yml --repo {slug} --ref master -f commit={rev}), then \
                 release again; nix remembers a miss for narinfo-cache-negative-ttl seconds. \
                 Nothing is released."
            )));
        }
        Fetched::Failed => {
            return Err(said(format!(
                "could not fetch the builds of {short}; see the message above. Nothing is released."
            )));
        }
    }
    let bin = at("bin").join("bin/suzatary");
    let answer = plugins::ask(
        &Plain,
        Question {
            bundles: Command::new(scripts.join("plugin-bundles.sh")),
            app: &tree,
            bin: &bin,
            instance: None,
            components: &at("plugins"),
            fetched: &scratch.join("admit-"),
            live: &roots.join("lock-"),
            repin_to: &scratch.join("instance-repinned.toml"),
        },
    )?;
    match answer {
        Answer::Unfetched => Err(said(
            "the plugin bundles the instance names could not be fetched (above). Nothing is \
             released.",
        )),
        Answer::Refused(words) => Err(said(format!(
            "{short} refuses a plugin bundle the instance names, in its own words:\n{words}\n\
             Nothing is released. Change the bundle, or the instance's pin (SUZATARY_INSTANCE names a changed file), \
             then release again."
        ))),
        // The deploy carries a re-pinned instance; a release writes none.
        Answer::Admitted {
            said: words,
            repinned: _,
        } => {
            say(&format!("the plugins' bundles are admitted: {words}"));
            Ok(AdmittedHead {
                rev: rev.clone(),
                bin,
            })
        }
    }
}
