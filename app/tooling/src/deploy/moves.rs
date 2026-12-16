use super::checks::Checked;
use super::ending::{Commit, Reached, locked};
use super::found::{Found, Site};
use super::host::{git, resolved};
use super::revision::Revision;
use super::{Deploy, builds, io, refused, say};
use crate::Error;
use crate::oid::Oid;
use crate::scratch::Scratch;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What the lock's move leaves for the rest of the deploy.
pub(super) struct Moved {
    /// What a person runs to go back, should the deploy stop once the units run the new app.
    pub(super) way_back: String,
    /// The app the lock named before the move.
    pub(super) previous: Oid,
}

/// One path the deploy writes in the user repository.
pub(super) struct Move {
    /// The path in the user repository.
    pub(super) path: String,
    /// The file it is written from.
    from: PathBuf,
    /// The blob the path was when the deploy read it, so a change since is refused, not lost.
    /// The lock has none: nothing but a deploy writes it, under the deploy's lock.
    before: Option<Oid>,
}

impl Deploy {
    /// Pauses the other app's runs, roots the previous app and commits the lock with what it
    /// carries; the way back a person reads should the deploy stop once the units run it.
    pub(super) fn move_lock(
        &mut self,
        found: &Found,
        revision: &Revision,
        checked: &Checked,
    ) -> Result<Moved, Error> {
        let (site, scratch) = (&found.site, self.scratch.path().to_owned());
        let lock = site.user.join("flake.lock");
        self.pause(&found.units, checked)?;
        // Every read of the instance before the commit is done.
        self.beside = None;

        let previous = self.host.ask(
            &mut self.lock_read(&lock, "revision"),
            format!(
                "could not read the rev {} names. Nothing moved.",
                lock.display()
            ),
        )?;
        let previous_oid = Oid::parse(&previous)?;
        let previous_ref = self.host.ask(
            &mut self.lock_read(&lock, "lockedRef"),
            format!(
                "could not read the branch {} pinned. Nothing moved.",
                lock.display()
            ),
        )?;
        let previous = if previous_ref == revision.branch {
            previous
        } else {
            format!("{previous} --ref {previous_ref}")
        };
        self.idle("before moving the lock", self.environment.roots_timeout)?;
        let roots = &site.roots;
        for name in builds(roots, "lock-") {
            self.host.act(
                Command::new("nix-store")
                    .arg("--add-root")
                    .arg(roots.join(format!("previous-{name}")))
                    .args(["--indirect", "-r"])
                    .arg(resolved(&roots.join(format!("lock-{name}"))))
                    .stdout(Stdio::null()),
                format!("could not root the previous app's {name}. Nothing moved."),
            )?;
        }

        let mut moves = vec![Move {
            path: "flake.lock".into(),
            from: scratch.join("flake.lock"),
            before: None,
        }];
        let carried = found
            .carried
            .as_ref()
            .filter(|carried| !same(&carried.copy, &found.instance));
        if let Some(carried) = carried {
            moves.push(Move {
                path: carried.path.clone(),
                from: carried.copy.clone(),
                before: Some(carried.blob.clone()),
            });
        }
        if !same(&scratch.join("flake.nix"), &site.user.join("flake.nix")) {
            moves.push(Move {
                path: "flake.nix".into(),
                from: scratch.join("flake.nix"),
                before: Some(found.flake_blob.clone()),
            });
        }
        let text = |path: &Path| std::fs::read_to_string(path).unwrap_or_default();
        let relocked = text(&scratch.join("flake.lock"));
        let commit = if relocked.trim_end() == text(&lock).trim_end() && moves.len() == 1 {
            say(format!(
                "the lock already names {}: deploying it again",
                self.short()
            ));
            self.record_pin(revision)?;
            None
        } else {
            Some(self.commit(site, revision, moves)?)
        };
        // Carries the previous instance when this deploy carried one: the old binary refuses the
        // new file. A rev that migrated a store is fixed forward.
        let way_back = match (carried, &commit) {
            (Some(carried), Some(commit)) => format!(
                "to go back, run: git -C {} show {}^:{} >/tmp/instance-before.toml && \
                 scripts/deploy.sh {previous} --instance /tmp/instance-before.toml (unless this \
                 rev migrated a store: then fix forward)",
                site.user.display(),
                commit.deployed.short(),
                carried.path
            ),
            (None, _) | (_, None) => format!(
                "to go back, run: scripts/deploy.sh {previous} (unless this rev migrated a store: \
                 then fix forward)"
            ),
        };
        if let Some(commit) = commit {
            self.reached = Reached::Committed {
                site: site.clone(),
                commit,
            };
        }
        Ok(Moved {
            way_back,
            previous: previous_oid,
        })
    }

    /// The roots run builds only a recorded pin (`scripts/followed.sh`). Recorded last before the
    /// lock moves, so every refusal before it moved nothing.
    fn record_pin(&self, revision: &Revision) -> Result<(), Error> {
        let (mirror, core) = (&revision.mirror, &revision.core);
        self.host.act(
            self.script("followed.sh")
                .arg("pin")
                .arg(mirror)
                .args([&core.to_string(), &revision.branch]),
            format!(
                "could not record the pin of {} in {}. Nothing moved.",
                core.short(),
                mirror.display()
            ),
        )
    }

    /// The "Deploy" commit of `moves`, under the push lock, each carried path refused where it
    /// moved since it was read; then checked out, so the path unit on the lock sees only a
    /// committed state.
    fn commit(&self, site: &Site, revision: &Revision, moves: Vec<Move>) -> Result<Commit, Error> {
        let user = &site.user;
        let push = site.git_dir.join("suzatary-push.lock");
        let push_lock = locked(&push).map_err(io(&push))?;
        for moved in &moves {
            let Some(before) = &moved.before else {
                continue;
            };
            let head = format!("HEAD:{}", moved.path);
            let now = self.host.text(&mut git(user, &["rev-parse", &head]))?;
            let pending = self.host.text(&mut git(
                user,
                &["status", "--porcelain", "--", &moved.path],
            ))?;
            if now != before.to_string() || !pending.is_empty() {
                let since = before.to_string();
                let (_, diff) = self
                    .host
                    .out(&mut git(user, &["diff", &since, "--", &moved.path]))?;
                return refused(format!(
                    "{} moved while {} built, and the carried file was made from the one before \
                     it; carrying it would lose this change:\n{diff}\nNothing moved. Make the \
                     carried file again from the one as it stands, and deploy again.",
                    moved.path,
                    self.short()
                ));
            }
        }
        let mut blobs = Vec::new();
        for moved in &moves {
            let mut store = git(user, &["hash-object", "-w", "--"]);
            let stored = self.host.ask(
                store.arg(&moved.from),
                format!(
                    "could not store {} in {}. Nothing moved.",
                    moved.path,
                    user.display()
                ),
            )?;
            blobs.push(Oid::parse(&stored)?);
        }
        self.record_pin(revision)?;
        let paths: Vec<&str> = moves.iter().map(|m| m.path.as_str()).collect();
        let subject = format!("Deploy {}", self.rev);
        if !commit_at(user, &paths, &blobs, &["-m", &subject]) {
            return refused(format!(
                "the deploy of {short} would not commit; see git's message above. Nothing moved \
                 but the pin of {short}, which the roots run admits only once a lock names it.",
                short = self.short()
            ));
        }
        let deployed = Oid::parse(&self.host.text(&mut git(user, &["rev-parse", "HEAD"]))?)?;
        self.host.act(
            &mut git(user, &[&["checkout", "HEAD", "--"][..], &paths].concat()),
            format!(
                "committed Deploy {} but could not check {} out into {}.",
                self.short(),
                paths.join(" "),
                user.display()
            ),
        )?;
        drop(push_lock);
        say(format!(
            "committed Deploy {} in {}",
            self.short(),
            user.display()
        ));
        Ok(Commit { deployed, moves })
    }
}

/// Commits each blob at its path on HEAD through an index of its own, so the working tree is not
/// written and a file the roots' path unit watches never holds a state no commit holds. `message`
/// is `git commit`'s message options. Whether the commit was made; git's words are on stderr.
pub(super) fn commit_at(user: &Path, paths: &[&str], blobs: &[Oid], message: &[&str]) -> bool {
    let Ok(dir) = Scratch::new() else {
        return false;
    };
    let index = dir.path().join("index");
    let indexed = |args: &[&str]| {
        git(user, args)
            .env("GIT_INDEX_FILE", &index)
            .status()
            .is_ok_and(|status| status.success())
    };
    indexed(&["read-tree", "HEAD"])
        && paths.iter().zip(blobs).all(|(path, blob)| {
            let entry = format!("100644,{blob},{path}");
            indexed(&["update-index", "--add", "--cacheinfo", &entry])
        })
        && indexed(&[&["commit", "--quiet"][..], message].concat())
}

/// Whether two files hold the same bytes; an unreadable one differs.
fn same(a: &Path, b: &Path) -> bool {
    matches!((std::fs::read(a), std::fs::read(b)), (Ok(a), Ok(b)) if a == b)
}
