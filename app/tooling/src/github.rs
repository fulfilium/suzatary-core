//! The poller's GitHub: its one read and its one write, which the tests replace.

use crate::outbound::{Checked, Text};
use crate::{Error, process, queue};
use std::ffi::OsString;
use std::process::Command;

/// What a poll asks of GitHub and posts to it.
pub(crate) trait GitHub {
    /// The answer to [`queue::QUERY`].
    fn queue(&mut self) -> Result<String, Error>;

    /// A status the door passed.
    fn post(&mut self, status: &Checked<Text>) -> Result<(), Error>;
}

/// GitHub through `gh`, logged in on the box.
pub(crate) struct Gh {
    pub(crate) program: OsString,
    pub(crate) owner: String,
    pub(crate) name: String,
}

impl GitHub for Gh {
    fn queue(&mut self) -> Result<String, Error> {
        let mut cmd = Command::new(&self.program);
        cmd.args(["api", "graphql", "-f", &format!("query={}", queue::QUERY)])
            .args([
                "-F",
                &format!("owner={}", self.owner),
                "-F",
                &format!("name={}", self.name),
            ]);
        process::out(&mut cmd)
    }

    fn post(&mut self, status: &Checked<Text>) -> Result<(), Error> {
        let mut cmd = Command::new(&self.program);
        cmd.args(status.status(&format!("{}/{}", self.owner, self.name))?);
        process::out(&mut cmd).map(|_| ())
    }
}
