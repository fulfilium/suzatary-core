use super::found::{Carried, Found};
use super::host::{git, resolved};
use super::revision::Revision;
use super::{Deploy, Worktree, io, refused, say, unlink};
use crate::Error;
use crate::oid::Oid;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The new app, rooted under `deploy-`, and the instance it was checked against.
pub(super) struct Checked {
    pub(super) app: PathBuf,
    pub(super) roots: PathBuf,
    /// The instance the new binary read: the served one, or a carried copy beside it.
    pub(super) instance: PathBuf,
    /// The instance as a person names it: the served one, or the carried file.
    pub(super) shown: PathBuf,
}

impl Checked {
    fn bin(&self) -> PathBuf {
        self.roots.join("deploy-bin/bin/suzatary")
    }

    /// The new binary run against the checked instance.
    fn cmd(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(self.bin());
        cmd.env("SUZATARY_REPO", &self.app)
            .arg("--instance")
            .arg(&self.instance)
            .args(args);
        cmd
    }
}

impl Deploy {
    /// What the new app must pass before the lock moves: the live half of its own gate against
    /// the served stores, and its own reading of the instance, the plugin bundles and the stores;
    /// the checked app and where its `/api/about` answers.
    pub(super) fn check(
        &mut self,
        found: &mut Found,
        revision: &Revision,
    ) -> Result<(Checked, String), Error> {
        let roots = &found.site.roots;
        // The instance the new app reads: a carried file is put beside the live one, so its
        // relative paths resolve alike, until `verify` has read it.
        let instance = match &found.carried {
            Some(carried) => self.place_beside(&found.instance, &carried.copy)?,
            None => found.instance.clone(),
        };
        let mut checked = Checked {
            app: revision.app.clone(),
            roots: roots.clone(),
            instance,
            shown: found.instance.clone(),
        };
        // A failed, reverted or killed deploy leaves its links, and the comparison after the roots
        // run must see only this one's.
        unlink(roots, &["deploy-", "admit-"]);
        self.fetch_builds(revision, roots)?;
        self.live_half(revision, &found.site.git_dir, &checked.instance)?;
        // Every output but the shell is in the store, so this builds the operator's shell alone.
        self.host.act(
            self.script("app-builds.sh")
                .arg(&revision.app)
                .arg(roots.join("deploy-")),
            format!(
                "the operator's shell of {} did not build; see nix's message above. Nothing \
                 moved.",
                self.short()
            ),
        )?;

        // `verify` writes nothing. An instance or store the new app refuses would crash-loop
        // every unit once the web restarted.
        let (status, said) = self.host.said(&mut checked.cmd(&["verify"]))?;
        if !status.success() {
            let (kind, file) = match &found.carried {
                Some(carried) => ("carried ", &carried.copy),
                None => ("", &found.instance),
            };
            return refused(format!(
                "{short} refuses the {kind}instance {} or one of the stores it names, in its own \
                 words:\n{said}\nNothing moved. A refusal of the instance (a section or plugin \
                 world {short} does not read) means the instance must change in the same deploy: \
                 write what {short} reads and pass it with --instance <file>. A store that is not \
                 in the form {short} reads needs its migration first; a store finding needs \
                 clearing first.",
                file.display(),
                short = self.short()
            ));
        }
        self.admit_plugins(found, &mut checked)?;
        if let Some(carried) = &found.carried {
            checked.shown.clone_from(&carried.copy);
        }
        say(format!(
            "{} reads {} and the stores it names",
            self.short(),
            checked.shown.display()
        ));
        self.migrated(&checked)?;

        // Read by the binary just built: the deployed one may not have the verb yet.
        let url = match &self.environment.app_url {
            Some(url) => url.clone(),
            None => match self
                .host
                .out(&mut checked.cmd(&["instance", "get", "web.app_url"]))?
            {
                (status, url) if status.success() && !url.is_empty() => url,
                (_, _) => {
                    return refused(format!(
                        "no app_url in {}; set SUZATARY_APP_URL. Nothing moved.",
                        checked.shown.display()
                    ));
                }
            },
        };
        let about = format!("{}/api/about", url.strip_suffix('/').unwrap_or(&url));
        Ok((checked, about))
    }

    /// The pinned commit's own live half, `merge-gate.sh --only-live --full` in its own
    /// `.#triage` shell, against the stores of `instance`. The worktree has one path, so cargo's
    /// fingerprints, which name it, hold from one deploy to the next; the target lives beside it.
    /// Every variable a gate's steps read is the shell's, never the caller's, but the instance and
    /// the target.
    fn live_half(
        &mut self,
        revision: &Revision,
        git_dir: &Path,
        instance: &Path,
    ) -> Result<(), Error> {
        let (mirror, core) = (&revision.mirror, &revision.core);
        let tree = git_dir.join("suzatary-deploy-live");
        self.worktree = None;
        let _ = git(mirror, &["worktree", "remove", "--force"])
            .arg(&tree)
            .stderr(Stdio::null())
            .status();
        match std::fs::remove_dir_all(&tree) {
            Err(source) if source.kind() != std::io::ErrorKind::NotFound => {
                return Err(Error::Io { path: tree, source });
            }
            Err(_) | Ok(()) => {}
        }
        self.host.run(&mut git(mirror, &["worktree", "prune"]))?;
        self.worktree = Some(Worktree {
            mirror: mirror.clone(),
            tree: tree.clone(),
        });
        self.host.act(
            git(mirror, &["worktree", "add", "--quiet", "--detach"])
                .arg(&tree)
                .arg(core.to_string()),
            format!(
                "could not write {} out to run its live half. Nothing moved.",
                core.short()
            ),
        )?;
        say(format!(
            "running the live half of {} against the stores of {} (no verdict is kept from \
             another run)",
            core.short(),
            instance.display()
        ));
        let mut gate = Command::new("nix");
        gate.args(["develop", ".#triage", "--command", "scripts/merge-gate.sh"])
            .args(["--only-live", "--full"])
            .current_dir(&tree)
            .stdout(std::io::stderr());
        for (name, _) in std::env::vars_os() {
            if name.to_str().is_some_and(crate::verbs::read_by_steps) {
                gate.env_remove(name);
            }
        }
        gate.env("SUZATARY_INSTANCE", instance)
            .env("CARGO_TARGET_DIR", git_dir.join("suzatary-deploy-target"))
            .env("SUZATARY_GATE_BUILDS", "cache");
        let status = self.host.run(&mut gate)?;
        verdict(status, core, self.short())
    }

    /// Each plugin the instance declares runs the bundle its table pins: those of the public
    /// plugins repository come from the binary cache, rooted under `admit-` so that `deploy-`
    /// holds only what the roots run also builds, and every bundle is held to its digests and to
    /// the host's laws over its tapes by the new binary. A bundle that is not the bytes the
    /// instance pins moves nothing, unless only its component was built again at the contract the
    /// running bundle has: the binary then writes the instance with that digest, and the deploy
    /// carries it as an --instance file.
    fn admit_plugins(&mut self, found: &mut Found, checked: &mut Checked) -> Result<(), Error> {
        self.host.act(
            self.script("plugin-bundles.sh")
                .arg(checked.bin())
                .arg(checked.roots.join("admit-"))
                .arg(&checked.instance),
            "a plugin bundle the instance names could not be fetched from the binary cache \
                 (above). Nothing moved.",
        )?;
        let repinned = self.scratch.path().join("instance-repinned.toml");
        let mut admit = checked.cmd(&["plugin", "admit", "--components"]);
        admit
            .arg(checked.roots.join("deploy-plugins"))
            .arg("--fetched")
            .arg(checked.roots.join("admit-"))
            .arg("--live")
            .arg(checked.roots.join("lock-"))
            .arg("--repin-to")
            .arg(&repinned);
        let (status, said) = self.host.said(&mut admit)?;
        if !status.success() {
            return refused(format!(
                "{} refuses a plugin bundle the instance names, in its own words:\n{said}\nNothing \
                 moved. Pin each table to the digests `nix run .#plugin-check -- <its bundle>` \
                 prints, and pass the instance with --instance <file>.",
                self.short()
            ));
        }
        say(format!("the plugins' bundles are admitted: {said}"));
        if std::fs::metadata(&repinned).is_ok_and(|file| file.len() > 0) {
            let carrying: Carried = match found.carried.take() {
                Some(carrying) => carrying,
                None => self.tracked(
                    &found.site.user,
                    &found.instance,
                    self.scratch.path().join("instance.toml"),
                )?,
            };
            std::fs::copy(&repinned, &carrying.copy).map_err(io(&carrying.copy))?;
            checked.instance = self.place_beside(&found.instance, &carrying.copy)?;
            found.carried = Some(carrying);
            say("the instance is carried with the components re-pinned above");
        }
        Ok(())
    }

    /// The new binary's check of every store's `.gitignore`: the library's `verify` reports one
    /// that does not name `.writes` only once a hold has written `.writes`, so before the first
    /// hold of the new pin it passes whatever the files say. Asked again once the timers stop,
    /// since a run of the older app can begin a store until then.
    pub(super) fn migrated(&self, checked: &Checked) -> Result<(), Error> {
        let (status, said) = self
            .host
            .said(&mut checked.cmd(&["migrate-ignores", "--check"]))?;
        if status.success() {
            return Ok(());
        }
        refused(format!(
            "a store's .gitignore is not in its present form, in {}'s words:\n{said}\nNothing \
             moved. Bring them first: SUZATARY_REPO={} {}/bin/suzatary --instance {} \
             migrate-ignores",
            self.short(),
            checked.app.display(),
            resolved(&checked.roots.join("deploy-bin")).display(),
            checked.shown.display()
        ))
    }
}

/// The live half's verdict from `merge-gate.sh`'s status: 0 green, 1 red, anything else none.
fn verdict(status: std::process::ExitStatus, core: &Oid, rev: &str) -> Result<(), Error> {
    use std::os::unix::process::ExitStatusExt as _;
    let core = core.short();
    match status.code() {
        Some(0) => {
            say(format!("the live half of {core} is green"));
            Ok(())
        }
        Some(1) => refused(format!(
            "the live half of {core} is RED (its failing steps above), so {rev} does not go live. \
             Nothing moved."
        )),
        exited => refused(format!(
            "the live half of {core} gave NO VERDICT (merge-gate.sh exited {}, above), so {rev} \
             does not go live. Nothing moved.",
            exited.unwrap_or_else(|| 128 + status.signal().unwrap_or(0))
        )),
    }
}
