//! `train`: the verbs of the merge train that `scripts/train.sh` has handed to a typed program.
#![forbid(unsafe_code)]

use std::process::ExitCode;
use suzatary_tooling::command::{Command, Says};
use suzatary_tooling::gate::Gate;
use suzatary_tooling::gate_run::Train;
use suzatary_tooling::matcher::Matcher;
use suzatary_tooling::public_tree::Script;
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
        Command::Read { commit, half, seen } => {
            let reading = table()?.read(half, seen, &git::tree(&commit)?)?;
            println!("{reading}");
            Ok(0)
        }
        Command::Nightly => Train::new(table()?)?.nightly(),
        Command::Release => suzatary_tooling::release::run(),
        Command::Failing { half, commit, says } => {
            let (train, commit) = (Train::new(table()?)?, git::commit(&commit)?);
            let lines = match says {
                Says::Lines => train.red(half, &commit)?.shown,
                Says::Steps => train.red(half, &commit)?.steps,
                Says::Scenes => train.red(half, &commit)?.scenes,
                Says::Logs => train.red_logs(half, &commit)?,
            };
            for line in lines {
                println!("{line}");
            }
            Ok(0)
        }
        Command::Live { touch, polls } => Train::new(table()?)?.live(&matcher()?, touch, polls),
        Command::Ruleset { timeout } => Train::new(table()?)?.ruleset(timeout),
        Command::Admit { pr, commit } => Train::new(table()?)?.admit(pr, &commit),
        Command::Locked { verb, command } => Train::new(table()?)?.locked(&verb, &command),
        Command::Context { repo, act } => suzatary_tooling::context::run(&repo, &act)
            .map(|()| 0)
            .map_err(|e| Error::Said(format!("{e:#}"))),
    }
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
