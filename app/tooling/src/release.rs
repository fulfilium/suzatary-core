//! `train release`: the release of what origin/master holds, cut on the box in a clean clone of
//! the public repository before a deploy. Each step is skipped where the repository it writes
//! already holds its result, so running it again repairs a release cut short:
//!
//! 1. The newest release on origin/master (a `Release:` trailer) is recorded on the roadmap if it
//!    is not.
//! 2. The pull requests merged since the last release are read from GitHub: each commit of
//!    master's first-parent chain after the newest one that moved `app/release.toml`, matched to
//!    the pull request whose merge commit it is. Their `Completes:` and `Advances:` lines name
//!    todos, each on the roadmap or the upkeep chain; an id found in neither stops the release.
//! 3. `suzatary release cut` folds `changelog.d/` into `CHANGELOG.md` and writes
//!    `app/release.toml`; the commit `release: <version>` and the tag `v<version>` are pushed in
//!    one atomic push that origin refuses if master moved.
//! 4. Each completed todo is recorded done where it is found, the roadmap's pin is moved to the
//!    release, and one roadmap commit names it in `Shipped:` and the advanced todos in
//!    `Advances:`, read by door 2 and pushed (`scripts/roadmap-push.sh`).
//!
//! `scripts/public-scan.sh` reads the commit and the tag before the push: a hit stops the release.

mod claim;
mod commit;

use crate::gate_run::{SCRIPTS, github_repo, said};
use crate::oid::Oid;
use crate::scratch::Scratch;
use crate::{Error, git, process};
use claim::{Claim, Kind, TodoId, claims, ids, on_roadmap};
use commit::{Commit, IDENTITY};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn say(text: &str) {
    eprintln!("release: {text}");
}

/// The branch or commit the clone was on, checked out again when the release ends.
struct Returns(String);

impl Returns {
    fn from_here() -> Result<Returns, Error> {
        match git::out(&["symbolic-ref", "--quiet", "--short", "HEAD"]) {
            Ok(branch) => Ok(Returns(branch)),
            Err(_) => git::out(&["rev-parse", "HEAD"]).map(Returns),
        }
    }
}

impl Drop for Returns {
    fn drop(&mut self) {
        let _ = git::cmd(&["checkout", "--quiet", &self.0])
            .stderr(Stdio::null())
            .status();
    }
}

#[derive(Deserialize)]
struct Pull {
    number: u32,
    merge_commit_sha: Option<String>,
}

#[derive(Deserialize)]
struct Described {
    body: Option<String>,
}

#[derive(Deserialize)]
struct Cut {
    version: String,
}

/// What a run knows once the clone is read: where the scripts are, which app cuts and records,
/// the roadmap's clone and the pull requests' repository.
struct Release {
    root: PathBuf,
    scripts: PathBuf,
    slug: String,
    bin: PathBuf,
    roadmap: PathBuf,
    scratch: Scratch,
}

/// Cuts and records the release; the status to exit with.
pub fn run() -> Result<u8, Error> {
    let root = git::top().map_err(|_| said("run it inside a clone of the public repository."))?;
    std::env::set_current_dir(&root).map_err(|source| Error::Io {
        path: root.clone(),
        source,
    })?;
    let dirty = git::out(&["status", "--porcelain"])?;
    if !dirty.is_empty() {
        let short = git::out(&["status", "--short"])?;
        return Err(said(format!(
            "the clone has changes, and a release commits what origin/master holds: commit or \
             stash them first:\n{short}"
        )));
    }
    let url = git::out(&["config", "--get", "remote.origin.url"])
        .map_err(|_| said("the clone has no origin."))?;
    let slug = github_repo(&url).ok_or_else(|| {
        said(format!(
            "origin ({url}) is not a GitHub repository, so no pull request can be read."
        ))
    })?;
    if !git::act(&["fetch", "--quiet", "--tags", "origin", "master"])? {
        return Err(said("origin could not be fetched."));
    }
    let _back = Returns::from_here()?;
    let master = git::commit("origin/master")?;
    let scripts = std::env::var_os(SCRIPTS).map_or_else(|| root.join("scripts"), PathBuf::from);
    let bin = app(&scripts, &master)?;
    let roadmap = process::out(Command::new(&bin).args(["release", "store"])).map_err(|e| {
        said(format!(
            "the deployment's plan store could not be found: {e}"
        ))
    })?;
    if roadmap.is_empty() {
        return Err(said(
            "the deployment mounts no roadmap, so no release is cut.",
        ));
    }
    let release = Release {
        root,
        scripts,
        slug,
        bin,
        roadmap: roadmap.into(),
        scratch: Scratch::new()?,
    };
    release.cut(&master)?;
    Ok(0)
}

/// The app of origin/master, which cuts and records; the deployed one where no cache holds it.
fn app(scripts: &Path, master: &Oid) -> Result<PathBuf, Error> {
    let script = scripts.join("app-bin.sh");
    let mut built = Command::new(&script);
    built.env("SUZATARY_APP_REV", master.to_string());
    if let Ok(out) = process::out(built.stderr(Stdio::inherit())) {
        return Ok(PathBuf::from(out).join("bin/suzatary"));
    }
    say(&format!(
        "no cache holds {}'s app: the deployed one runs in its place",
        master.short()
    ));
    let deployed = process::out(Command::new(&script).arg("--deployed"))
        .map_err(|_| said("there is no deployed app either (scripts/deploy.sh <rev> first)."))?;
    Ok(PathBuf::from(deployed).join("bin/suzatary"))
}

impl Release {
    fn roadmap_git(&self, args: &[&str]) -> Command {
        let mut cmd = git::cmd(&["-C"]);
        cmd.arg(&self.roadmap).args(args);
        cmd
    }

    fn app(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(&self.bin);
        cmd.args(args);
        cmd
    }

    fn script(&self, name: &str) -> Command {
        let mut cmd = Command::new(self.scripts.join(name));
        cmd.env("SUZATARY_BIN", &self.bin);
        cmd
    }

    fn cut(&self, master: &Oid) -> Result<(), Error> {
        let fetched = self.roadmap_git(&["fetch", "--quiet", "origin", "master"]);
        if !process::succeeds({ fetched }.stderr(Stdio::inherit()), Stdio::inherit())? {
            return Err(said("the roadmap's origin could not be fetched."));
        }
        let newest = git::out(&[
            "log",
            "--first-parent",
            "--format=%H %(trailers:key=Release,valueonly,separator=)",
            "origin/master",
        ])?
        .lines()
        .find_map(|line| {
            let (commit, version) = line.split_once(' ')?;
            (!version.trim().is_empty()).then(|| commit.to_owned())
        });
        if let Some(newest) = newest {
            self.record(&Oid::parse(&newest)?)?;
        }

        let base = released_at("origin/master")?.ok_or_else(|| {
            said("origin/master holds no app/release.toml, so it has no last release.")
        })?;
        let last = last_version(&master.to_string())?;
        if base == *master {
            println!(
                "nothing to release: origin/master {} is the release {last}",
                master.short()
            );
            return Ok(());
        }
        let merged = self.merged(&base, &master.to_string())?;
        let completes = ids(&merged, Kind::Completes);
        let advances = ids(&merged, Kind::Advances);

        // The cut reads the roadmap as its origin publishes it now, and names that commit.
        let tasks = Oid::parse(&process::out(&mut self.roadmap_git(&[
            "rev-parse",
            "--verify",
            "origin/master",
        ]))?)?;
        let store = self.scratch.path().join("roadmap");
        self.unpack(&tasks, &store)?;
        let public = self.on_roadmap(&store, &completes)?;
        let public_advances = self.on_roadmap(&store, &advances)?;

        if !git::act(&["checkout", "--quiet", "--detach", &master.to_string()])? {
            return Err(said(format!(
                "{} could not be checked out.",
                master.short()
            )));
        }
        let mut cut = self.app(&["release", "cut", "--tree"]);
        cut.arg(&self.root)
            .arg("--store")
            .arg(&store)
            .args(["--last", &last]);
        for todo in &public {
            cut.args(["--completes", todo.as_str()]);
        }
        let printed = process::out(cut.stderr(Stdio::inherit()))
            .map_err(|_| said("the release could not be cut (above). Nothing is released."))?;
        let Cut { version } = serde_json::from_str(&printed).map_err(|e| {
            said(format!(
                "suzatary release cut printed no version ({e}): {printed}"
            ))
        })?;
        let tag = format!("v{version}");
        let on_origin = git::holds(&[
            "ls-remote",
            "--exit-code",
            "--tags",
            "origin",
            &format!("refs/tags/{tag}"),
        ])?;
        if on_origin {
            return Err(said(format!(
                "origin has {tag} already, a tag no release on master names: move or delete it, \
                 then release again. Nothing is released."
            )));
        }
        let message = Commit {
            version: &version,
            completes: &public,
            advances: &public_advances,
            tasks: &tasks,
        };
        Self::commit_and_tag(&message, &tag)?;
        self.publish(master, &tag, &version)
    }

    /// The commit and the tag, as the public identity alone, with the files the cut wrote.
    fn commit_and_tag(message: &Commit<'_>, tag: &str) -> Result<(), Error> {
        let staged = git::act(&["add", "--", "CHANGELOG.md", "app/release.toml"])?
            && git::act(&[
                "rm",
                "-rq",
                "--cached",
                "--ignore-unmatch",
                "--",
                "changelog.d",
            ])?;
        if !staged {
            return Err(said(
                "the cut's files could not be staged (above). Nothing is released.",
            ));
        }
        let public = |mut cmd: Command| {
            cmd.envs(IDENTITY);
            cmd
        };
        let mut commit = public(git::cmd(&[
            "-c",
            "commit.gpgSign=false",
            "commit",
            "--quiet",
            "-m",
        ]));
        commit
            .arg(message.subject())
            .args(["-m", &message.trailers()]);
        if !process::succeeds(&mut commit, Stdio::inherit())? {
            return Err(said(format!(
                "the release {} did not commit (a hook?). Nothing is released.",
                message.version
            )));
        }
        let mut tagged = public(git::cmd(&[
            "-c",
            "tag.gpgSign=false",
            "tag",
            "--force",
            "--annotate",
            "--message",
        ]));
        tagged
            .arg(format!("Suzatary {}", message.version))
            .args([tag, "HEAD"]);
        if !process::succeeds(&mut tagged, Stdio::inherit())? {
            return Err(said(format!(
                "{tag} could not be made. Nothing is released."
            )));
        }
        Ok(())
    }

    /// The scan of the commit and the tag, then the atomic push, then the record.
    fn publish(&self, master: &Oid, tag: &str, version: &str) -> Result<(), Error> {
        let untag = || {
            let _ = git::cmd(&["tag", "--delete", tag])
                .stdout(Stdio::null())
                .status();
        };
        let mut scan = self.script("public-scan.sh");
        scan.args(["--tag", tag])
            .arg(&self.root)
            .arg(format!("{master}..HEAD"));
        if !process::succeeds(&mut scan, Stdio::inherit())? {
            untag();
            return Err(said(format!(
                "the leak guard did not clear the release {version} (above: a hit, or a scan that \
                 did not run whole). Nothing is released."
            )));
        }
        let pushed = git::act(&[
            "push",
            "--quiet",
            "--atomic",
            "origin",
            "HEAD:refs/heads/master",
            &format!("refs/tags/{tag}"),
        ])?;
        if !pushed {
            untag();
            return Err(said(format!(
                "origin refused master and {tag} (did master move?): run scripts/train.sh \
                 release again. Nothing is released."
            )));
        }
        let released = git::commit("HEAD")?;
        git::act(&["fetch", "--quiet", "origin", "master"])?;
        println!("released: {version}, master is {released}, tagged {tag}");
        self.record(&released)?;
        println!(
            "next, by the maintainer, now: the deploy waits for the publication run to fill the \
             binary cache, and builds none of the app\n  scripts/deploy.sh {released}"
        );
        Ok(())
    }

    /// The release at `rev` recorded on the roadmap, where it is not yet.
    fn record(&self, rev: &Oid) -> Result<(), Error> {
        let version = trailer_of(rev, "Release")?;
        if self.shipped(rev, "origin/master")? {
            return Ok(());
        }
        if !self.shipped(rev, "HEAD")? {
            let before = format!("{rev}^");
            let base = released_at(&before)?.ok_or_else(|| {
                said(format!(
                    "no release comes before {}, so nothing says what it completed.",
                    rev.short()
                ))
            })?;
            let merged = self.merged(&base, &before)?;
            let completed: Vec<&Claim> = merged
                .iter()
                .filter(|c| c.kind == Kind::Completes)
                .collect();
            if !completed.is_empty() {
                let mut done = self.app(&["release", "complete", "--release", &version]);
                done.args(completed.iter().map(|c| c.todo.as_str()));
                for claim in &completed {
                    done.args(["--note", &claim.note(&version)]);
                }
                let recorded = process::succeeds(&mut done, Stdio::inherit())?;
                if !recorded {
                    return Err(said(format!(
                        "the todos {version} completed are not all recorded done (above): run \
                         scripts/train.sh release again."
                    )));
                }
            }
            self.pin(rev)?;
        }
        let advances = trailer_of(rev, "Advances")?;
        let mut push = self.script("roadmap-push.sh");
        push.arg(&self.roadmap)
            .arg(format!("Ship {version}"))
            .arg(format!("Release: {version}"))
            .arg(format!("Shipped: {rev}"));
        if !advances.is_empty() {
            push.arg(format!("Advances: {advances}"));
        }
        if !process::succeeds(&mut push, Stdio::inherit())? {
            return Err(said(format!(
                "{version} is recorded in the roadmap's clone and not pushed (above): run \
                 scripts/train.sh release again."
            )));
        }
        println!("recorded: {version} on the roadmap");
        Ok(())
    }

    /// Whether a commit of the roadmap at `at` names `rev` in its `Shipped:` trailer.
    fn shipped(&self, rev: &Oid, at: &str) -> Result<bool, Error> {
        let log = process::out(&mut self.roadmap_git(&[
            "log",
            "--format=%(trailers:key=Shipped,valueonly,separator=%x2C)",
            at,
        ]))?;
        Ok(log.lines().any(|line| line == rev.to_string()))
    }

    /// The roadmap's pin moved to `rev`, which the lock must then name.
    fn pin(&self, rev: &Oid) -> Result<(), Error> {
        let mut lock = Command::new("nix");
        lock.args(["flake", "lock", "--update-input", "suzatary"])
            .current_dir(&self.roadmap);
        if !process::succeeds(&mut lock, Stdio::inherit())? {
            return Err(said("the roadmap's pin could not be moved (above)."));
        }
        let path = self.roadmap.join("flake.lock");
        let text = std::fs::read_to_string(&path).map_err(|source| Error::Io { path, source })?;
        if text.contains(&format!("\"rev\": \"{rev}\"")) {
            Ok(())
        } else {
            Err(said(format!(
                "the roadmap's flake.lock does not pin {}: master moved since, so run \
                 scripts/train.sh release again.",
                rev.short()
            )))
        }
    }

    /// What the pull requests merged on the first-parent chain `from..to` claim, in order.
    fn merged(&self, from: &Oid, to: &str) -> Result<Vec<Claim>, Error> {
        let mut found = Vec::new();
        let range = format!("{from}..{to}");
        for commit in git::out(&["rev-list", "--first-parent", "--reverse", &range])?.lines() {
            let short = &commit[..12.min(commit.len())];
            let pulls: Vec<Pull> = Self::gh(&format!("repos/{}/commits/{commit}/pulls", self.slug))
                .map_err(|e| {
                    said(format!("GitHub could not say which pull request merged {short} ({e}). Nothing is released."))
                })?;
            let mut numbers = pulls
                .iter()
                .filter(|pull| pull.merge_commit_sha.as_deref() == Some(commit))
                .map(|pull| pull.number)
                .peekable();
            if numbers.peek().is_none() {
                say(&format!(
                    "{short} is the merge of no pull request, so it completes nothing"
                ));
            }
            for n in numbers {
                let described: Described = Self::gh(&format!("repos/{}/pulls/{n}", self.slug))
                    .map_err(|e| {
                        said(format!(
                            "GitHub could not give #{n}'s description ({e}). Nothing is released."
                        ))
                    })?;
                found.extend(claims(n, described.body.as_deref().unwrap_or(""))?);
            }
        }
        Ok(found)
    }

    fn gh<T: for<'de> Deserialize<'de>>(endpoint: &str) -> Result<T, String> {
        let text =
            process::out(Command::new("gh").args(["api", endpoint])).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| format!("its answer is not what was asked: {e}"))
    }

    /// The todos among `todos` the roadmap at `store` holds; one found nowhere stops the release.
    fn on_roadmap(&self, store: &Path, todos: &[&TodoId]) -> Result<Vec<TodoId>, Error> {
        if todos.is_empty() {
            return Ok(Vec::new());
        }
        let mut known = self.app(&["release", "known", "--store"]);
        known
            .arg(store)
            .args(todos.iter().map(|todo| todo.as_str()));
        let found = process::output(known.stderr(Stdio::inherit()))?;
        if !found.status.success() {
            return Err(said(
                "a Completes: or Advances: todo is on neither the roadmap nor the upkeep chain \
                 (above). Nothing is released.",
            ));
        }
        Ok(on_roadmap(&String::from_utf8_lossy(&found.stdout)))
    }

    /// The roadmap's tree at `rev`, written out under `into`.
    fn unpack(&self, rev: &Oid, into: &Path) -> Result<(), Error> {
        let failed = || {
            said(format!(
                "the roadmap at {} could not be written out.",
                rev.short()
            ))
        };
        std::fs::create_dir(into).map_err(|source| Error::Io {
            path: into.into(),
            source,
        })?;
        let mut archive = self.roadmap_git(&["archive", &rev.to_string()]);
        let mut archive = archive
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|_| failed())?;
        let tar = Command::new("tar")
            .arg("-x")
            .arg("-C")
            .arg(into)
            .stdin(archive.stdout.take().ok_or_else(failed)?)
            .status()
            .map_err(|_| failed())?;
        if archive.wait().map_err(|_| failed())?.success() && tar.success() {
            Ok(())
        } else {
            Err(failed())
        }
    }
}

/// The values of the trailer `key` on `rev`, a line each.
fn trailer_of(rev: &Oid, key: &str) -> Result<String, Error> {
    let format = format!("--format=%(trailers:key={key},valueonly,separator= )");
    let text = git::out(&["log", "-1", &format, &rev.to_string()])?;
    Ok(text
        .lines()
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n"))
}

/// The newest commit of `rev`'s first-parent chain that moved `app/release.toml`: the last release.
fn released_at(rev: &str) -> Result<Option<Oid>, Error> {
    let at = git::out(&[
        "log",
        "--first-parent",
        "-1",
        "--format=%H",
        rev,
        "--",
        "app/release.toml",
    ])?;
    if at.is_empty() {
        Ok(None)
    } else {
        Oid::parse(&at).map(Some)
    }
}

/// The version `app/release.toml` names at `rev`.
fn last_version(rev: &str) -> Result<String, Error> {
    let file = git::out(&["show", &format!("{rev}:app/release.toml")])?;
    file.lines()
        .find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"'))
        .map(str::to_owned)
        .ok_or_else(|| said(format!("app/release.toml at {rev} names no version.")))
}
