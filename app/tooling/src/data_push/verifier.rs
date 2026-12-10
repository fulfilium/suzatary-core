//! The program that judges the data: the stores' fsck, and the list of public stores.

use super::tree::Transport;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The deployed program, or, in a dry run alone, one the caller names: a push's verifier is
/// never a variable away.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Verifier {
    /// The code checkout's `scripts/app-bin.sh`.
    Deployed,
    Named(PathBuf),
}

impl Verifier {
    /// `<program> <args>` as this run may start it, over the data tree `instance` names.
    pub(super) fn app(
        &self,
        repo: &Path,
        instance: &Path,
        transport: Transport,
        args: &[&str],
    ) -> Command {
        let mut cmd = match self {
            Verifier::Deployed => Command::new(repo.join("scripts").join("app-bin.sh")),
            Verifier::Named(program) => Command::new(program),
        };
        cmd.args(args).env("SUZATARY_INSTANCE", instance);
        transport.apply(&mut cmd);
        cmd
    }
}
