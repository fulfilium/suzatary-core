//! What `train` was asked to do, parsed once from its arguments, and run.

use crate::core_settings::{self, Touch};
use crate::data_tree::DataTree;
use crate::gate::Gate;
use crate::gate_run::Train;
use crate::unserved::{self, Mode};
use crate::{Error, Table, git};
use std::process::ExitCode;

pub(crate) const USAGE: &str = "usage: train nightly [--instance <file>]
       train data-tree
       train core-settings [--dry] [<owner>/<repo>]
       train cache-unserved closure|list <in> <dir>
       train adopt-signatures
       train data-push [--repo <dir>] [--instance <file>] dry [--with <program>] | commit <message>
       train deploy <rev> [--instance <file>] [--flake <file>] [--ref <branch>]
       train release
       train journeys
       train merge-gate [--full|--nightly] [--no-live|--only-live] [--steps <a,b>] | --list | --affected <rev> [...] | --unread [...]
       train context [--repo <dir>] [files [<unit>] | external <name> <dir> | order <unit> [<cut>]]";

/// One verb of the tool, its arguments parsed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Command {
    Context {
        repo: std::path::PathBuf,
        act: crate::context::Act,
    },
    /// `instance`: the data tree's instance file, else `SUZATARY_INSTANCE`, else the checkout's link.
    Nightly {
        instance: Option<std::path::PathBuf>,
    },
    /// The data root the gate's live half reads, printed; a refusal where it is no data tree.
    DataTree,
    Release,
    CoreSettings {
        touch: Touch,
        repo: Option<String>,
    },
    AdoptSignatures,
    DataPush(crate::data_push::Push),
    Deploy(crate::deploy::Asked),
    MergeGate(crate::steps::Asked),
    /// The core journeys of this checkout over a copy of the stores.
    Journeys,
    CacheUnserved {
        mode: Mode,
        input: std::path::PathBuf,
        dir: std::path::PathBuf,
    },
}

fn usage(why: &str) -> Error {
    Error::Usage(format!("{why}\n{USAGE}"))
}

impl Command {
    pub(crate) fn parse(args: &[String]) -> Result<Command, Error> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        match words[..] {
            ["nightly", ref rest @ ..] => match Command::instance_of(rest)? {
                (instance, left) if left.is_empty() => Ok(Command::Nightly { instance }),
                _ => Err(usage("unknown arguments")),
            },
            ["data-tree"] => Ok(Command::DataTree),
            ["release"] => Ok(Command::Release),
            ["context", "--repo", repo, ref rest @ ..] => Command::context(repo, rest),
            ["context", ref rest @ ..] => Command::context(".", rest),
            ["adopt-signatures"] => Ok(Command::AdoptSignatures),
            ["data-push", ref rest @ ..] => {
                crate::data_push::Push::parse(rest).map(Command::DataPush)
            }
            ["core-settings", ref rest @ ..] => Command::core_settings(rest),
            ["deploy", ref rest @ ..] => crate::deploy::Asked::parse(rest).map(Command::Deploy),
            ["merge-gate", ref rest @ ..] => {
                crate::steps::Asked::parse(rest).map(Command::MergeGate)
            }
            ["journeys"] => Ok(Command::Journeys),
            ["cache-unserved", mode, input, dir] => Ok(Command::CacheUnserved {
                mode: match mode {
                    "closure" => Mode::Closure,
                    "list" => Mode::List,
                    _ => return Err(usage("unknown arguments")),
                },
                input: input.into(),
                dir: dir.into(),
            }),
            _ => Err(usage("unknown arguments")),
        }
    }

    /// `[--dry] [<owner>/<repo>]`, in either order.
    fn core_settings(words: &[&str]) -> Result<Command, Error> {
        let (dry, names): (Vec<&str>, Vec<&str>) = words.iter().partition(|w| **w == "--dry");
        let touch = if dry.is_empty() {
            Touch::Post
        } else {
            Touch::Dry
        };
        let repo = match names[..] {
            [] => None,
            [name] if !name.starts_with('-') => Some(name.to_owned()),
            _ => return Err(usage("unknown arguments")),
        };
        Ok(Command::CoreSettings { touch, repo })
    }

    /// `--instance <file>` taken out of `words`, with the words left.
    fn instance_of<'a>(
        words: &[&'a str],
    ) -> Result<(Option<std::path::PathBuf>, Vec<&'a str>), Error> {
        match words.iter().position(|word| *word == "--instance") {
            None => Ok((None, words.to_vec())),
            Some(at) => match words.get(at + 1) {
                Some(file) if !file.starts_with('-') => {
                    let rest = [&words[..at], &words[at + 2..]].concat();
                    Ok((Some(file.into()), rest))
                }
                _ => Err(usage("--instance names an instance file")),
            },
        }
    }

    fn context(repo: &str, words: &[&str]) -> Result<Command, Error> {
        use crate::context::Act;
        let act = match words {
            [] => Act::Show,
            ["files"] => Act::Files(None),
            ["files", unit] => Act::Files(Some((*unit).to_owned())),
            ["external", name, checkout] => Act::External {
                name: (*name).to_owned(),
                checkout: checkout.into(),
            },
            ["order", unit] => Act::Order {
                unit: (*unit).to_owned(),
                cut: None,
            },
            ["order", unit, cut] => Act::Order {
                unit: (*unit).to_owned(),
                cut: Some(cut.into()),
            },
            _ => return Err(usage("unknown arguments")),
        };
        Ok(Command::Context {
            repo: repo.into(),
            act,
        })
    }
}

/// The program `train`: its arguments parsed and run, and the status to exit with.
#[must_use]
pub fn main() -> ExitCode {
    if let Err(e) = crate::supervisor::keep_children() {
        eprintln!("train: the children's statuses could not be kept for the waits: {e}");
        return ExitCode::from(3);
    }
    let args: Result<Vec<String>, Error> = std::env::args_os()
        .skip(1)
        .map(|arg| {
            arg.into_string()
                .map_err(|arg| Error::Usage(format!("{} is not UTF-8", arg.to_string_lossy())))
        })
        .collect();
    match args.and_then(|args| Command::parse(&args)).and_then(run) {
        Ok(status) => ExitCode::from(status),
        Err(error) => {
            eprintln!("train: {error}");
            ExitCode::from(error.status())
        }
    }
}

/// Runs `command` in the working directory's repository; the status to exit with.
fn run(command: Command) -> Result<u8, Error> {
    match command {
        Command::Nightly { instance } => Train::new(table()?, instance.as_deref())?.nightly(),
        Command::DataTree => data_tree(),
        Command::Release => crate::release::run(),
        Command::AdoptSignatures => crate::adopt_signatures::run(),
        Command::DataPush(push) => crate::data_push::run(&push),
        Command::MergeGate(asked) => crate::steps::run(&asked),
        Command::Deploy(asked) => crate::deploy::run(&asked),
        Command::Journeys => crate::journeys::here().map(|()| 0),
        Command::CacheUnserved { mode, input, dir } => unserved::run(mode, &input, &dir),
        Command::CoreSettings { touch, repo } => core_settings(touch, repo),
        Command::Context { repo, act } => crate::context::run(&repo, &act)
            .map(|()| 0)
            .map_err(|e| Error::Said(format!("{e:#}"))),
    }
}

/// The data root of the tree a gate here judges against, printed; nothing where there is none.
fn data_tree() -> Result<u8, Error> {
    if let Some(tree) = DataTree::asked(&git::top()?, None)? {
        println!("{}", tree.root().display());
    }
    Ok(0)
}

/// Core's settings, of the repository named or the one the remote `core` names.
fn core_settings(touch: Touch, repo: Option<String>) -> Result<u8, Error> {
    let repo = match repo {
        Some(repo) => repo,
        None => git::core_repo()?,
    };
    core_settings::run(&repo, touch)
}

fn table() -> Result<Table, Error> {
    Ok(Table::at(
        &git::common_dir()?.join("train").join("gates"),
        &gate()?,
    ))
}

/// The merge gate's table, or under the guards' seam a stub gate's, keyed by the stub's bytes.
#[cfg_attr(
    not(feature = "seams"),
    expect(clippy::unnecessary_wraps, reason = "only a stub's key asks git")
)]
fn gate() -> Result<Gate, Error> {
    #[cfg(feature = "seams")]
    if let Some(stub) = seam("SUZATARY_TRAIN_GATE") {
        return Ok(Gate::stub(&git::hash_object(std::path::Path::new(&stub))?));
    }
    Ok(Gate::merge_gate())
}

#[cfg(feature = "seams")]
fn seam(name: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(name).filter(|value| !value.is_empty())
}
