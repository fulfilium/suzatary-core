use super::host::git;
use super::{Deploy, refused, say};
use crate::Error;
use crate::oid::Oid;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The commit the lock will name, and where it comes from.
pub(super) struct Revision {
    /// The URL of the input the flake declares.
    pub(super) remote: String,
    pub(super) branch: String,
    /// The deploy's mirror of the branch, in the user repository's git directory.
    pub(super) mirror: PathBuf,
    pub(super) core: Oid,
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
        let core = self.resolve(&mirror, &remote, &branch)?;
        // A tree without it predates deploys by lock; its scripts would write under a read-only
        // code root.
        let input = format!("{core}:nix/app-input.nix");
        let mut held = git(&mirror, &["cat-file", "-e", &input]);
        if !self.host.run(held.stderr(Stdio::null()))?.success() {
            return refused(format!(
                "{} predates deploys by lock ({} has no nix/app-input.nix); deploy a later rev. \
                 Nothing moved.",
                self.rev,
                core.short()
            ));
        }
        // Computed beside the user repository: locking it in place would copy its tracked files,
        // the stores among them, into the Nix store.
        let scratch = self.scratch.path();
        let pin = self.host.ask(
            &mut self.declared(asked, &["--argstr", "rev", &core.to_string()], "pinned"),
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
            core,
            app: app.into(),
        })
    }

    /// The commit of the followed branch that the rev deploys: itself on the first-parent chain,
    /// or the publication whose `Source:` trailer names it.
    fn resolve(&self, mirror: &Path, remote: &str, branch: &str) -> Result<Oid, Error> {
        let rev = self.rev.to_string();
        let first_parent = self.host.run(
            self.script("followed.sh")
                .arg("check")
                .arg(mirror)
                .args([remote, branch, &rev])
                .stderr(Stdio::null()),
        )?;
        if first_parent.success() {
            return Ok(self.rev.clone());
        }
        let core = self.trailer_of(mirror, remote, branch, "Source")?;
        if let Some(skipped) = self.trailer_of(mirror, remote, branch, "Skipped")? {
            return refused(format!(
                "{rev} was skipped by publish, never published ({} of {branch} names it in a \
                 Skipped: trailer): its tree did not pass the leak guard, so it cannot go live. \
                 Deploy a later rev. Nothing moved.",
                skipped.short()
            ));
        }
        let Some(core) = core else {
            return refused(format!(
                "{rev} is neither a commit of the first-parent chain of {branch} of {remote} nor a \
                 source a commit of it names in a Source: trailer: only a commit the branch took, \
                 or a landed commit scripts/train.sh published, goes live (a fix not yet landed: \
                 --ref <its branch>; a user repository whose flake.nix still declares another \
                 repository: --flake). Nothing moved."
            ));
        };
        say(format!(
            "{} is published as {} of {remote}",
            self.short(),
            core.short()
        ));
        Ok(core)
    }

    /// The first commit of the branch's first-parent chain whose trailer `key` names the rev.
    fn trailer_of(
        &self,
        mirror: &Path,
        remote: &str,
        branch: &str,
        key: &str,
    ) -> Result<Option<Oid>, Error> {
        let format = format!("--format=%H%x09%(trailers:key={key},valueonly,separator=%x09)");
        let head = format!("refs/heads/{branch}");
        let log = self.host.ask(
            &mut git(mirror, &["log", "--first-parent", &format, &head]),
            format!("could not read the log of {branch} of {remote}. Nothing moved."),
        )?;
        let rev = self.rev.to_string();
        log.lines()
            .find_map(|line| {
                let mut fields = line.split('\t');
                let commit = fields.next()?;
                fields.any(|named| named == rev).then_some(commit)
            })
            .map(Oid::parse)
            .transpose()
    }
}
