//! `train data-push`: the only path by which what the box wrote reaches the data repository. It
//! checks the data alone and builds nothing (the code it runs passed the merge gate), then each
//! public store's clone goes through `scripts/roadmap-push.sh`, behind door 2.
//!
//! The agent that triggers it reads attacker-controlled mail, so the push stages only data: a
//! committed `scripts/hourly-triage.sh` would run as the trusted wrapper next time.

mod entry;
mod judged;
pub mod pushed;
mod tree;
mod verifier;

use crate::{Error, git, process};
use clap::{Parser, Subcommand, builder::NonEmptyStringValueParser};
use entry::Walk;
use judged::Judged;
use pushed::{Extras, LINES, PUSHED, is_store_ignore, own_ignore};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use tree::{Transport, Tree};
use verifier::Verifier;

/// What the push is asked to do, and where.
#[derive(Parser, Clone, PartialEq, Eq, Debug)]
#[command(name = "data-push")]
pub struct Push {
    /// The code checkout whose scripts the push calls; the working directory's by default.
    #[arg(long, env = "SUZATARY_REPO")]
    pub repo: Option<PathBuf>,
    /// The instance file of the data tree; the checkout's by default. A push that guessed its
    /// data tree would verify one tree and commit another.
    #[arg(long, env = "SUZATARY_INSTANCE")]
    pub instance: Option<PathBuf>,
    #[command(subcommand)]
    pub mode: Mode,
}

#[derive(Subcommand, Clone, PartialEq, Eq, Debug)]
pub enum Mode {
    /// Every check, and what would be committed; nothing is committed, moved or pushed, and no
    /// remote is read or written.
    Dry {
        /// The program that verifies, in place of the deployed one.
        #[arg(long)]
        with: Option<PathBuf>,
    },
    /// The data committed with `message` and pushed.
    Commit {
        #[arg(value_parser = NonEmptyStringValueParser::new())]
        message: String,
    },
}

impl Push {
    pub fn parse(words: &[&str]) -> Result<Push, Error> {
        Push::try_parse_from(std::iter::once("data-push").chain(words.iter().copied()))
            .map_err(|e| Error::Usage(e.to_string()))
    }
}

/// The push over one data tree.
struct Run<'a> {
    repo: PathBuf,
    instance: PathBuf,
    tree: Tree,
    extras: Extras,
    mode: &'a Mode,
    verifier: Verifier,
}

/// Runs the push; the data's failure is the run's, after the public stores have been pushed.
pub fn run(push: &Push) -> Result<u8, Error> {
    let run = Run::of(push)?;
    let data = run.data();
    let public = run.public();
    data.and(public).map(|()| 0)
}

fn say(text: &str) {
    println!("data-push: {text}");
}

impl<'a> Run<'a> {
    fn of(push: &'a Push) -> Result<Run<'a>, Error> {
        let canonical = |path: &PathBuf| {
            std::fs::canonicalize(path).map_err(|source| Error::Io {
                path: path.clone(),
                source,
            })
        };
        let repo = match &push.repo {
            Some(repo) => repo.clone(),
            None => git::top()?,
        };
        let instance = push
            .instance
            .clone()
            .unwrap_or_else(|| repo.join("instance.toml"));
        if !instance.is_file() {
            return Err(Error::Usage(format!(
                "no instance file at {}\n  Set SUZATARY_INSTANCE=/path/to/instance.toml (the data \
                 tree's), or run from a checkout that holds one. Refusing rather than pushing blind.",
                instance.display()
            )));
        }
        // The code checkout's `instance.toml` is a link to the data tree's.
        let data = canonical(&instance)?
            .parent()
            .map(PathBuf::from)
            .unwrap_or_default();
        let repo = canonical(&repo)?;
        let (verifier, transport) = match &push.mode {
            Mode::Dry { with } => (
                with.clone().map_or(Verifier::Deployed, Verifier::Named),
                Transport::Closed,
            ),
            Mode::Commit { .. } => (Verifier::Deployed, Transport::Open),
        };
        Ok(Run {
            instance,
            extras: if data == repo {
                Extras::None
            } else {
                Extras::Beside
            },
            tree: Tree::new(data, transport),
            repo,
            mode: &push.mode,
            verifier,
        })
    }

    /// `<verifier> <args>`, whether it succeeded.
    fn app(&self, args: &[&str]) -> Result<bool, Error> {
        Ok(process::status(&mut self.command(args))?.success())
    }

    fn command(&self, args: &[&str]) -> Command {
        self.verifier
            .app(&self.repo, &self.instance, self.tree.transport(), args)
    }

    /// The data repository's commit and push.
    fn data(&self) -> Result<(), Error> {
        // One push at a time (the voice server and the timer can both land here); one lock per
        // repository, in its git directory.
        let lock = self
            .tree
            .out(&["rev-parse", "--path-format=absolute", "--git-dir"])?;
        let lock = PathBuf::from(lock).join("suzatary-push.lock");
        let _held = File::options()
            .create(true)
            .append(true)
            .open(&lock)
            .and_then(|file| file.lock().map(|()| file))
            .map_err(|source| Error::Io { path: lock, source })?;

        let stage = self.stage()?;
        // Asked before verifying, so a quiet pass every five minutes verifies nothing.
        let pending = if stage.is_empty() {
            Vec::new()
        } else {
            self.tree.status(&stage)?
        };
        if pending.is_empty() {
            say("nothing to commit");
            return Ok(());
        }
        let husked = Self::append_only(&pending)?;
        self.verify()?;
        self.lines_are_whole()?;
        self.husks_were_whole(&husked)?;
        self.report_outside()?;
        self.commit(&stage)
    }

    /// Each pushed path, and each extra, that names a file git could stage, as a glob pathspec. A
    /// path naming none (a store before its first object) is left out: `git add` refuses it.
    fn stage(&self) -> Result<Vec<String>, Error> {
        let mut stage = Vec::new();
        let paths = PUSHED
            .iter()
            .map(pushed::Pushed::staged)
            .chain(self.extras.paths());
        for path in paths {
            let spec = format!(":(glob){path}");
            let named = self.tree.out(&[
                "ls-files",
                "--cached",
                "--others",
                "--exclude-standard",
                "--",
                &spec,
            ])?;
            if named.is_empty() {
                say(&format!("{path} names nothing git could stage; skipped"));
            } else {
                stage.push(spec);
            }
        }
        Ok(stage)
    }

    /// The paths of the lines' objects a change turned into husks. Objects are only ever added, so
    /// any other change under a store's objects is a history rewrite and is not pushed.
    fn append_only(pending: &[entry::Entry]) -> Result<Vec<String>, Error> {
        let (mut rewrites, mut husked) = (Vec::new(), Vec::new());
        for entry in pending
            .iter()
            .filter(|entry| PUSHED.iter().any(|pushed| pushed.walks(&entry.path)))
        {
            match entry.walk() {
                Walk::Added => {}
                Walk::Husked => husked.push(entry.path.clone()),
                Walk::Rewritten => rewrites.push(entry.path.clone()),
            }
        }
        if rewrites.is_empty() {
            Ok(husked)
        } else {
            Err(Error::Said(format!(
                "APPEND-ONLY VIOLATION under a store's objects/ — a modification or deletion of an \
                 object is a history rewrite and will not be pushed:\n{}",
                rewrites.join("\n")
            )))
        }
    }

    /// The stores' fsck. A store opened as its program's alone whose record a door left stale, one
    /// the box's watch did not see, is recorded and verified again, so such a door stops no push;
    /// the record writes only the store's own ignored files.
    fn verify(&self) -> Result<(), Error> {
        if self.app(&["verify"])? {
            return Ok(());
        }
        match self.mode {
            // A dry run writes nothing, a record included: it says what a push would do and stops.
            Mode::Dry { .. } => Err(Error::Said(
                "dry run; a push would record the stores opened as their program's alone and verify \
                 again; nothing is recorded"
                    .to_owned(),
            )),
            Mode::Commit { .. } => {
                eprintln!(
                    "data-push: recording the stores opened as their program's alone, then verifying again"
                );
                // The second verify judges: a store whose record failed (a plugin's, never
                // pushed) stops the push only if it fails that verify too.
                let _ = self.app(&["prodrome", "record", "--opened", "alone"]);
                if self.app(&["verify"])? {
                    Ok(())
                } else {
                    Err(Error::Said(
                        "verify found the above, so nothing is committed; a .gitignore that does not \
                         name .writes is brought by: scripts/app-bin.sh --deployed migrate-ignores; a \
                         record of heads older than its objects (a pull, a copy or a restore) by: \
                         scripts/app-bin.sh --deployed prodrome record"
                            .to_owned(),
                    ))
                }
            }
        }
    }

    /// A new line is a whole: a husk enters history only in place of the whole a commit held.
    fn lines_are_whole(&self) -> Result<(), Error> {
        let objects = format!("{LINES}/objects");
        for entry in self.tree.status(&[objects])?.iter().filter(|e| e.is_new()) {
            let path = self.tree.path(&entry.path);
            let bytes = std::fs::read(&path).map_err(|source| Error::Io {
                path: path.clone(),
                source,
            })?;
            let name = entry.path.rsplit('/').next().unwrap_or_default();
            let hash = format!("{:x}", Sha256::digest(&bytes));
            if name.strip_suffix(".py") != Some(&hash) {
                return Err(Error::Said(format!(
                    "{} does not hash to its name, and no commit held its whole",
                    entry.path
                )));
            }
        }
        Ok(())
    }

    /// Each husk checked by `verify --husked` against the whole the last commit held.
    fn husks_were_whole(&self, husked: &[String]) -> Result<(), Error> {
        if husked.is_empty() {
            return Ok(());
        }
        let was = crate::scratch::Scratch::new()?;
        for path in husked {
            let name = path.rsplit('/').next().unwrap_or_default();
            let whole = was.path().join(name);
            std::fs::write(&whole, self.tree.blob(&format!("HEAD:{path}"))?).map_err(|source| {
                Error::Io {
                    path: whole,
                    source,
                }
            })?;
        }
        let dir = was.path().to_string_lossy();
        if self.app(&["verify", "--husked", &dir])? {
            Ok(())
        } else {
            Err(Error::Said(
                "a husk is not the whole the last commit held".to_owned(),
            ))
        }
    }

    /// Said, never refused: only the stage is staged and the staged set is judged, so a file
    /// outside it cannot ride along either way.
    fn report_outside(&self) -> Result<(), Error> {
        let outside: Vec<String> = self
            .tree
            .status(&[])?
            .into_iter()
            .map(|entry| entry.path)
            .filter(|path| !self.extras.admits_path(path))
            .collect();
        if !outside.is_empty() {
            let stores: Vec<String> = PUSHED.iter().map(pushed::Pushed::staged).collect();
            say(&format!(
                "files outside the agent's set are modified (NOT committed): {}",
                outside.join(" ")
            ));
            say(&format!(
                "committing only {} — expected while a human is working here.",
                stores.join(" ")
            ));
        }
        Ok(())
    }

    /// The stage goes into a copy of the index; every path it differs from HEAD by must be one
    /// the push admits, or nothing is committed. The judged copy becomes the index.
    fn commit(&self, stage: &[String]) -> Result<(), Error> {
        let index =
            self.tree
                .out(&["rev-parse", "--path-format=absolute", "--git-path", "index"])?;
        let judged = Judged::of(PathBuf::from(index))?;
        let staged = self.tree.with_index(judged.path());
        let mut add = vec!["add", "-A", "--"];
        add.extend(stage.iter().map(String::as_str));
        staged.out(&add)?;
        let names = staged.names(&["diff", "--cached", "--no-renames", "--name-only", "-z"])?;
        let refused: Vec<&str> = names
            .iter()
            .map(String::as_str)
            .filter(|name| !self.extras.admits_path(name))
            .collect();
        if !refused.is_empty() {
            return Err(Error::Said(format!(
                "the staged set holds files the allowlist refuses, so nothing is committed:\n{}",
                refused.join("\n")
            )));
        }
        // A store writes its own `.gitignore` (the Prodrome's SPEC §3), so its record of heads and
        // the mark of its last hold stay on the box.
        for name in names.iter().filter(|name| is_store_ignore(name)) {
            let content = staged.out(&["show", &format!(":{name}")]).ok();
            if !content.is_some_and(|content| own_ignore(&content)) {
                return Err(Error::Said(format!(
                    "{name} is not the store's own `/.heads` and `/.writes`, so nothing is committed; \
                     scripts/app-bin.sh --deployed migrate-ignores --check says what each store lacks"
                )));
            }
        }
        // Else an empty commit would fail a clean run.
        if staged.holds(&["diff", "--cached", "--quiet"])? {
            say("nothing in the pushed stores changed — nothing to commit");
            return Ok(());
        }
        match self.mode {
            Mode::Dry { .. } => {
                say("dry run; it would commit:");
                staged.act(&["diff", "--cached", "--no-renames", "--name-status"])
            }
            Mode::Commit { message } => {
                judged.adopt()?;
                self.tree.act(&["commit", "-m", message])?;
                self.tree.act(&["push"])?;
                say("committed and pushed");
                Ok(())
            }
        }
    }

    /// Each public store, pushed behind door 2 under `roadmap-push.sh`'s own subject: the data
    /// push's message is private, and none of it reaches a public commit. `instance public` names
    /// each store by its clone, branch and directory, tab-separated.
    fn public(&self) -> Result<(), Error> {
        let stores = process::out(&mut self.command(&["instance", "public"]))?;
        let mut stopped = Ok(());
        for line in stores.lines().filter(|line| !line.is_empty()) {
            let [clone, branch, directory] = line.split('\t').collect::<Vec<_>>()[..] else {
                return Err(Error::Said(format!(
                    "`instance public` printed {line:?}, not a clone, a branch and a directory"
                )));
            };
            match self.mode {
                Mode::Dry { .. } => {
                    say(&format!(
                        "dry run; would push {directory} of {clone} to {branch} through roadmap-push.sh"
                    ));
                }
                Mode::Commit { .. } => {
                    let mut push = Command::new(self.repo.join("scripts").join("roadmap-push.sh"));
                    push.args([clone, branch, directory]).stdin(Stdio::null());
                    // 1: door 2 refused, and roadmap-push.sh filed it on the upkeep chain, once.
                    if !matches!(process::status(&mut push)?.code(), Some(0 | 1)) {
                        stopped = Err(Error::Said(format!("roadmap-push.sh stopped on {clone}")));
                    }
                }
            }
        }
        stopped
    }
}
