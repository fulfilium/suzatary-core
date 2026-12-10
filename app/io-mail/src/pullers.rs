//! The puller of the one account kind that is not a plugin's: mbsync from the Proton Bridge.

use std::path::PathBuf;

use suzatary_mail::mail::fault::Fault;
use suzatary_mail::mail::puller::{Puller, Unpulled};

use crate::sync::{said, tail};
use suzatary_io_access::run::Cmd;

/// Looked up on `PATH`.
pub const MBSYNC: &str = "mbsync";

/// A Proton account through mbsync from the Bridge, pinned to the deployment's configuration
/// with `-c`, since which file it reads is a security property.
pub struct Mbsync {
    pub program: PathBuf,
    /// The deployment's `mbsyncrc`.
    pub config: PathBuf,
    pub channel: String,
}

impl Puller for Mbsync {
    fn pull(&self, _since: chrono::NaiveDate) -> Result<String, Unpulled> {
        // mbsync's `PassCmd` asks the secret store, so it is given what the store reads.
        ran(&Cmd::new(&self.program)
            .arg("-c")
            .arg(&self.config)
            .arg(&self.channel)
            .pass(suzatary_io_access::secrets::STORE))
    }
}

/// A syncing program's last line when it exited zero, or its failure's last line.
fn ran(cmd: &Cmd) -> Result<String, Unpulled> {
    said(cmd)
        .map(|output| tail(&output))
        .map_err(|failed| Unpulled {
            class: Fault::Unclassified,
            said: tail(&failed),
        })
}
