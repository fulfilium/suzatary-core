use super::host::git;
use super::{Deploy, refused};
use crate::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Where the rev the lock will name comes from, and its tree.
pub(super) struct Revision {
    /// The URL of the input the flake declares.
    pub(super) remote: String,
    pub(super) branch: String,
    /// The deploy's mirror of the branch, in the user repository's git directory.
    pub(super) mirror: PathBuf,
    /// The app's tree in the store, as the scratch lock names it.
    pub(super) app: PathBuf,
}

impl Deploy {
    /// `nix eval` of `attr` of the input the scratch copy of the flake declares.
    fn declared(&self, branch: Option<&str>, extra: &[&str], attr: &str) -> Command {
        let mut cmd = Command::new("nix");
        cmd.args(["eval", "--raw", "--file"])
            .arg(self.environment.scripts.join("../nix/app-input.nix"))
            .args(["--argstr", "flake"])
            .arg(self.scratch.path().join("flake.nix"));
        if let Some(branch) = branch {
            cmd.args(["--argstr", "ref", branch]);
        }
        cmd.args(extra).arg(attr);
        cmd
    }

    /// The revision resolved and pinned in the scratch copy of the lock. Asked of the branch
    /// itself in a mirror: Nix's fetch answers from its own cache any rev it has ever fetched.
    pub(super) fn revision(&self, asked: Option<&str>, git_dir: &Path) -> Result<Revision, Error> {
        let remote = self.host.ask(
            &mut self.declared(asked, &[], "remote"),
            "could not read the suzatary input the flake declares. Nothing moved.",
        )?;
        let branch = self.host.ask(
            &mut self.declared(asked, &[], "branch"),
            "could not read the branch the flake declares. Nothing moved.",
        )?;
        let mirror = git_dir.join("suzatary-followed.git");
        self.host.act(
            self.script("followed.sh")
                .arg("fetch")
                .arg(&mirror)
                .args([&remote, &branch]),
            format!("could not fetch {branch} from {remote}. Nothing moved."),
        )?;
        self.followed(&mirror, &remote, &branch)?;
        let rev = &self.rev;
        // A tree without it predates deploys by lock; its scripts would write under a read-only
        // code root.
        let input = format!("{rev}:nix/app-input.nix");
        let mut held = git(&mirror, &["cat-file", "-e", &input]);
        if !self.host.run(held.stderr(Stdio::null()))?.success() {
            return refused(format!(
                "{rev} predates deploys by lock (it has no nix/app-input.nix); deploy a later rev. \
                 Nothing moved."
            ));
        }
        // Computed beside the user repository: locking it in place would copy its tracked files,
        // the stores among them, into the Nix store.
        let scratch = self.scratch.path();
        let pin = self.host.ask(
            &mut self.declared(asked, &["--argstr", "rev", &rev.to_string()], "pinned"),
            "could not pin the input the flake declares. Nothing moved.",
        )?;
        self.host.act(
            Command::new("nix")
                .args(["flake", "lock", "--override-input", "suzatary", &pin])
                .arg(format!("path:{}", scratch.display())),
            format!("nix would not pin {pin}; see its message above. Nothing moved."),
        )?;
        let app = self.host.ask(
            &mut self.lock_read(&scratch.join("flake.lock"), "source.outPath"),
            "could not read the app the new lock names. Nothing moved.",
        )?;
        Ok(Revision {
            remote,
            branch,
            mirror,
            app: app.into(),
        })
    }

    /// Refuses a rev the followed branch did not take on its first-parent chain.
    fn followed(&self, mirror: &Path, remote: &str, branch: &str) -> Result<(), Error> {
        let rev = self.rev.to_string();
        let first_parent = self.host.run(
            self.script("followed.sh")
                .arg("check")
                .arg(mirror)
                .args([remote, branch, &rev])
                .stderr(Stdio::null()),
        )?;
        if first_parent.success() {
            return Ok(());
        }
        refused(format!(
            "{rev} is not a commit of the first-parent chain of {branch} of {remote}: only a \
             commit the branch took goes live (a fix not yet landed: --ref <its branch>; a user \
             repository whose flake.nix still declares another repository: --flake). Nothing \
             moved."
        ))
    }
}
