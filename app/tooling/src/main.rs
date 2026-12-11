//! `train`: the verbs of the merge train that `scripts/train.sh` has handed to a typed program.
#![forbid(unsafe_code)]

use std::process::ExitCode;
use suzatary_tooling::command::{Command, QueueAsked};
use suzatary_tooling::core_settings::{self, Queue, Settle};
use suzatary_tooling::data_tree::DataTree;
use suzatary_tooling::gate::Gate;
use suzatary_tooling::gate_run::Train;
use suzatary_tooling::live::Touch;
use suzatary_tooling::matcher::Matcher;
use suzatary_tooling::public_tree::Script;
use suzatary_tooling::unserved;
use suzatary_tooling::{Error, Table, git};

fn main() -> ExitCode {
    if let Err(e) = suzatary_tooling::supervisor::keep_children() {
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
        Command::Nightly { instance } => {
            Train::new(table()?)?.gating(instance.as_deref())?.nightly()
        }
        Command::DataTree => data_tree(),
        Command::Release => suzatary_tooling::release::run(),
        Command::Live {
            touch,
            polls,
            instance,
        } => Train::new(table()?)?
            .gating(instance.as_deref())?
            .live(&matcher()?, touch, polls),
        Command::Admit { pr, commit } => Train::new(table()?)?.admit(pr, &commit),
        Command::AdoptSignatures => suzatary_tooling::adopt_signatures::run(),
        Command::DataPush(push) => suzatary_tooling::data_push::run(&push),
        Command::MergeGate(asked) => suzatary_tooling::steps::run(&asked),
        Command::Deploy(asked) => suzatary_tooling::deploy::run(&asked),
        Command::CacheUnserved { mode, input, dir } => unserved::run(mode, &input, &dir),
        Command::CoreSettings { touch, queue, repo } => core_settings(touch, queue, repo),
        Command::Context { repo, act } => suzatary_tooling::context::run(&repo, &act)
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

/// Core's settings, the queue's ruleset asked before any write, so a timeout it refuses sets nothing.
fn core_settings(touch: Touch, queue: QueueAsked, repo: Option<String>) -> Result<u8, Error> {
    let queue = match queue {
        QueueAsked::Untouched => Queue::Untouched,
        QueueAsked::Off => Queue::Off,
        QueueAsked::Shadow { timeout } => Queue::Shadow(Train::new(table()?)?.ruleset(timeout)?),
    };
    let repo = match repo {
        Some(repo) => repo,
        None => Train::new(table()?)?.repo()?.to_owned(),
    };
    core_settings::run(&Settle { repo, queue }, touch)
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

/// The checkout's `public-tree.sh` and the deployed app, or under the guards' seams their stubs.
fn matcher() -> Result<Matcher, Error> {
    #[cfg(feature = "seams")]
    let script = seam("SUZATARY_TRAIN_PUBLIC").map(|path| Script::stub(path.into()));
    #[cfg(not(feature = "seams"))]
    let script = None;
    let script = script.map_or_else(Script::of_checkout, Ok)?;
    #[cfg(feature = "seams")]
    if let Some(bin) = seam("SUZATARY_TRAIN_BIN") {
        return Ok(Matcher::stub(bin.into(), &script));
    }
    Matcher::deployed(&script)
}

#[cfg(feature = "seams")]
fn seam(name: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(name).filter(|value| !value.is_empty())
}
