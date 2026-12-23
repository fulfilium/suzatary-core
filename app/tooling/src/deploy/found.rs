use super::host::{git, systemctl};
use super::{Asked, Beside, Deploy, io, refused};
use crate::Error;
use crate::oid::Oid;
use crate::system::System;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// The box as the deploy found it, before it builds anything: the units' environment, the user
/// repository and the files it carries.
pub(super) struct Found {
    pub(super) site: Site,
    /// The instance file `suzatary-web` serves.
    pub(super) instance: PathBuf,
    /// The units of `suzatary-app.target`, each restarted onto the new app.
    pub(super) units: Vec<String>,
    pub(super) carried: Option<Carried>,
    /// `flake.nix`'s blob when the deploy began: a change since is refused, not lost.
    pub(super) flake_blob: Oid,
}

/// The user repository and the roots the units read: what a stop after the commit acts on.
#[derive(Clone)]
pub(super) struct Site {
    pub(super) user: PathBuf,
    pub(super) git_dir: PathBuf,
    pub(super) roots: PathBuf,
}

/// A carried instance, read once into the scratch directory, and where it goes.
#[derive(Clone)]
pub(super) struct Carried {
    pub(super) copy: PathBuf,
    /// The served instance's path in the user repository, which the deploy commit writes.
    pub(super) path: String,
    /// That path's blob when the deploy began.
    pub(super) blob: Oid,
}

impl Deploy {
    /// The box, each refusal naming what to do; the deploy's lock taken.
    pub(super) fn find(&mut self, asked: &Asked) -> Result<Found, Error> {
        let scratch = self.scratch.path().to_owned();
        // A carried file is read once, here: what is checked is what is committed.
        let copied = match &asked.instance {
            Some(file) => Some(carry(
                file,
                &scratch.join("instance.toml"),
                "instance file",
            )?),
            None => None,
        };
        if let Some(file) = &asked.flake {
            carry(file, &scratch.join("flake.nix"), "flake")?;
        }
        if std::env::var_os("XDG_RUNTIME_DIR").is_none_or(|dir| dir.is_empty()) {
            return refused(format!(
                "XDG_RUNTIME_DIR is unset, so systemctl --user would answer empty; export \
                 XDG_RUNTIME_DIR=/run/user/{}. Nothing moved.",
                rustix::process::getuid().as_raw()
            ));
        }
        let (site, instance) = self.site()?;
        let units = self.units()?;
        let user = &site.user;
        self.lock(user, &site.git_dir)?;
        let pending = self.host.text(&mut git(
            user,
            &["status", "--porcelain", "--", "flake.lock", "flake.nix"],
        ))?;
        if !pending.is_empty() {
            return refused(format!(
                "{} has uncommitted changes to its flake, which a deploy commit would sweep up. \
                 Nothing moved:\n{pending}",
                user.display()
            ));
        }
        if File::open(&instance).is_err() {
            let named = instance.display().to_string();
            return refused(format!(
                "suzatary-web names no readable instance file ({}). Nothing moved.",
                if named.is_empty() { "none" } else { &named }
            ));
        }
        let carried = match copied {
            Some(copy) => Some(self.tracked(user, &instance, copy)?),
            None => None,
        };
        if asked.flake.is_none() {
            let flake = scratch.join("flake.nix");
            std::fs::copy(user.join("flake.nix"), &flake).map_err(io(&flake))?;
        }
        let lock = user.join("flake.lock");
        std::fs::copy(&lock, scratch.join("flake.lock")).map_err(io(&lock))?;
        let flake_blob = self.blob(
            user,
            "flake.nix",
            format!(
                "{} tracks no flake.nix declaring the app. Nothing moved.",
                user.display()
            ),
        )?;
        Ok(Found {
            site,
            instance,
            units,
            carried,
            flake_blob,
        })
    }

    /// `suzatary-web`'s user repository, roots and instance file, as its unit's environment names
    /// them.
    fn site(&self) -> Result<(Site, PathBuf), Error> {
        let named = self.host.ask(
            &mut systemctl(&[
                "show",
                "-p",
                "Environment",
                "--value",
                "suzatary-web.service",
            ]),
            "could not read suzatary-web's environment from systemctl --user. Nothing moved.",
        )?;
        let value = |key: &str| {
            named
                .split_whitespace()
                .filter_map(|pair| pair.split_once('='))
                .filter(|(name, value)| *name == key && !value.is_empty())
                .map(|(_, value)| PathBuf::from(value))
                .next_back()
        };
        let (Some(user), Some(roots)) = (value("SUZATARY_USER_REPO"), value("SUZATARY_ROOTS"))
        else {
            return refused(format!(
                "suzatary-web carries no SUZATARY_USER_REPO or SUZATARY_ROOTS: the box runs \
                 units from before the lock deploys, or none; {} first. Nothing moved.",
                update_units(self.environment.system)
            ));
        };
        let instance = value("SUZATARY_INSTANCE").unwrap_or_default();
        if !user.join(".git").is_dir() {
            return refused(format!(
                "no user repository at {} (a clone of its own). Nothing moved.",
                user.display()
            ));
        }
        if !user.join("flake.lock").is_file() {
            return refused(format!(
                "{} has no flake.lock naming the app. Nothing moved.",
                user.display()
            ));
        }
        let git_dir = PathBuf::from(
            self.host
                .text(&mut git(&user, &["rev-parse", "--absolute-git-dir"]))?,
        );
        Ok((
            Site {
                user,
                git_dir,
                roots,
            },
            instance,
        ))
    }

    fn units(&self) -> Result<Vec<String>, Error> {
        let units: Vec<String> = self
            .host
            .ask(
                &mut systemctl(&["show", "-p", "ConsistsOf", "--value", "suzatary-app.target"]),
                "could not read suzatary-app.target from systemctl --user. Nothing moved.",
            )?
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        if units.is_empty() {
            return refused(format!(
                "no unit is part of suzatary-app.target: the box runs units from before a deploy \
                 restarted every unit that runs the app. To fix it, {}. Nothing moved.",
                update_units(self.environment.system)
            ));
        }
        Ok(units)
    }

    /// The deploy's lock, held until the deploy ends.
    fn lock(&mut self, user: &Path, git_dir: &Path) -> Result<(), Error> {
        let path = git_dir.join("suzatary-deploy.lock");
        let held = File::options()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .map_err(io(&path))?;
        match held.try_lock() {
            Ok(()) => {
                self.held = Some(held);
                Ok(())
            }
            Err(TryLockError::WouldBlock) => refused(format!(
                "another deploy is running in {}. Nothing moved.",
                user.display()
            )),
            Err(TryLockError::Error(source)) => Err(Error::Io { path, source }),
        }
    }

    /// The blob `path` is at HEAD in `user`, or `refusal` where HEAD has none.
    fn blob(&self, user: &Path, path: &str, refusal: impl Into<String>) -> Result<Oid, Error> {
        let named = self.host.ask(
            &mut git(user, &["rev-parse", &format!("HEAD:{path}")]),
            refusal,
        )?;
        Oid::parse(&named)
    }

    /// The served instance's path and blob in the user repository, which must track it, so the
    /// deploy commit can hold the carried file and a revert can put the old one back.
    pub(super) fn tracked(
        &self,
        user: &Path,
        instance: &Path,
        copy: PathBuf,
    ) -> Result<Carried, Error> {
        let untracked = || {
            Error::Said(format!(
                "the instance suzatary-web serves, {}, is not a file {} tracks, so a deploy cannot \
                 carry it. Nothing moved.",
                instance.display(),
                user.display()
            ))
        };
        let (Ok(at), Ok(top)) = (std::fs::canonicalize(instance), std::fs::canonicalize(user))
        else {
            return Err(untracked());
        };
        let path = at
            .strip_prefix(&top)
            .map_err(|_| untracked())?
            .to_string_lossy()
            .into_owned();
        let listed = self.host.run(
            git(user, &["ls-files", "--error-unmatch", "--", &path])
                .stdout(Stdio::null())
                .stderr(Stdio::null()),
        )?;
        if !listed.success() {
            return Err(untracked());
        }
        let pending = self
            .host
            .text(&mut git(user, &["status", "--porcelain", "--", &path]))?;
        if !pending.is_empty() {
            return refused(format!(
                "{} has uncommitted changes to {path}, which the carried file would overwrite. \
                 Nothing moved:\n{pending}",
                user.display()
            ));
        }
        // The old web may save settings into it during the build; the move checks this blob again.
        let head = format!("HEAD:{path}");
        let blob = Oid::parse(&self.host.text(&mut git(user, &["rev-parse", &head]))?)?;
        Ok(Carried { copy, path, blob })
    }

    /// The carried instance put beside the live one, the instance the new app reads until the
    /// commit.
    pub(super) fn place_beside(&mut self, instance: &Path, copy: &Path) -> Result<PathBuf, Error> {
        let beside = instance
            .parent()
            .unwrap_or(Path::new("."))
            .join(format!(".deploy-instance-{}.toml", std::process::id()));
        self.beside = Some(Beside(beside.clone()));
        std::fs::copy(copy, &beside).map_err(io(&beside))?;
        Ok(beside)
    }
}

/// `file` read once into `copy`.
fn carry(file: &Path, copy: &Path, what: &str) -> Result<PathBuf, Error> {
    let bytes = std::fs::read(file).map_err(|_| {
        Error::Said(format!(
            "no readable {what} at {} to carry. Nothing moved.",
            file.display()
        ))
    })?;
    std::fs::write(copy, bytes).map_err(io(copy))?;
    Ok(copy.to_owned())
}

/// How the units of this system move to the current app.
fn update_units(system: System) -> &'static str {
    match system {
        System::NixOs => {
            "update the suzatary input of the NixOS configuration, which pins the module apart \
             from the user repository's lock, to this rev or later, then run nixos-rebuild switch"
        }
        System::Other => "run `nix run --refresh git+<app>#box -- install`",
    }
}
