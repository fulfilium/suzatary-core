//! What `train` was asked to do, parsed once from its arguments.

use crate::Error;
use crate::live::{Polls, Touch};
use crate::unserved::Mode;

pub(crate) const USAGE: &str = "usage: train nightly [--instance <file>]
       train live [--dry] [--watch] [--instance <file>]
       train data-tree
       train core-settings [--dry] [--queue shadow|off [--timeout <minutes>]] [<owner>/<repo>]
       train cache-unserved closure|list <in> <dir>
       train adopt-signatures
       train admit <pr> <commit>
       train data-push [--repo <dir>] [--instance <file>] dry [--with <program>] | commit <message>
       train release
       train gate-steps list | affected <rev> [--no-live|--only-live] [--steps <a,b>] | declare [...] | read-by <step> <spec>
       train context [--repo <dir>] [files [<unit>] | external <name> <dir> | order <unit> [<cut>]]";

/// What `core-settings` is asked to do with the merge queue; a timeout is for a queue set on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum QueueAsked {
    Untouched,
    Shadow { timeout: Option<u64> },
    Off,
}

/// One verb of the tool, its arguments parsed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Command {
    /// The context budget of the repository at `repo`.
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
    /// The release of origin/master, cut in a clone of the public repository.
    Release,
    Live {
        touch: Touch,
        polls: Polls,
        instance: Option<std::path::PathBuf>,
    },
    Admit {
        pr: u32,
        commit: crate::oid::Oid,
    },
    /// Core's repository settings, the merge queue's among them.
    CoreSettings {
        touch: Touch,
        queue: QueueAsked,
        repo: Option<String>,
    },
    /// Device signatures adopted on this box.
    AdoptSignatures,
    /// The data tree's commit and push, or a dry run of both.
    DataPush(crate::data_push::Push),
    /// The merge gate's step table and its selection, as `scripts/merge-gate.sh` reads them.
    GateSteps(crate::steps::Asked),
    /// What a publication run sends to the binary cache.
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
    pub fn parse(args: &[String]) -> Result<Command, Error> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        match words[..] {
            ["nightly", ref rest @ ..] => match Command::instance_of(rest)? {
                (instance, left) if left.is_empty() => Ok(Command::Nightly { instance }),
                _ => Err(usage("unknown arguments")),
            },
            ["data-tree"] => Ok(Command::DataTree),
            ["release"] => Ok(Command::Release),
            ["live", ref rest @ ..] => Command::live(rest),
            ["admit", n, commit] => match n.parse() {
                Ok(pr) if !n.starts_with(['0', '+']) => Ok(Command::Admit {
                    pr,
                    commit: crate::oid::Oid::parse(commit)?,
                }),
                _ => Err(usage(&format!("\"{n}\" is not a pull request number"))),
            },
            ["context", "--repo", repo, ref rest @ ..] => Command::context(repo, rest),
            ["context", ref rest @ ..] => Command::context(".", rest),
            ["adopt-signatures"] => Ok(Command::AdoptSignatures),
            ["data-push", ref rest @ ..] => {
                crate::data_push::Push::parse(rest).map(Command::DataPush)
            }
            ["core-settings", ref rest @ ..] => Command::core_settings(rest),
            ["gate-steps", ref rest @ ..] => {
                crate::steps::Asked::parse(rest).map(Command::GateSteps)
            }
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

    /// `[--dry] [--queue shadow|off [--timeout <minutes>]] [<owner>/<repo>]`, the flags in any order.
    fn core_settings(words: &[&str]) -> Result<Command, Error> {
        enum Switch {
            Shadow,
            Off,
        }
        let (mut touch, mut queue, mut timeout) = (Touch::Post, None, None);
        let mut rest = words.iter();
        let mut repo = None;
        while let Some(word) = rest.next() {
            match *word {
                "--dry" => touch = Touch::Dry,
                "--queue" => match rest.next() {
                    Some(&"shadow") => queue = Some(Switch::Shadow),
                    Some(&"off") => queue = Some(Switch::Off),
                    _ => return Err(usage("--queue is shadow or off")),
                },
                "--timeout" => match rest.next().map(|m| (m, m.parse::<u64>())) {
                    Some((m, Ok(minutes))) if !m.starts_with('+') && minutes > 0 => {
                        timeout = Some(minutes);
                    }
                    _ => return Err(usage("--timeout is a number of minutes")),
                },
                flag if flag.starts_with('-') => return Err(usage("unknown arguments")),
                name if repo.is_none() => repo = Some(name.to_owned()),
                _ => return Err(usage("unknown arguments")),
            }
        }
        let queue = match (queue, timeout) {
            (None, None) => QueueAsked::Untouched,
            (Some(Switch::Shadow), timeout) => QueueAsked::Shadow { timeout },
            (Some(Switch::Off), None) => QueueAsked::Off,
            (Some(Switch::Off) | None, Some(_)) => {
                return Err(usage("--timeout goes with --queue shadow"));
            }
        };
        Ok(Command::CoreSettings { touch, queue, repo })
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

    /// `--dry` and `--watch`, each at most once, in either order, and `--instance <file>`.
    fn live(words: &[&str]) -> Result<Command, Error> {
        let (instance, words) = Command::instance_of(words)?;
        let (touch, polls) = match words[..] {
            [] => (Touch::Post, Polls::Once),
            ["--dry"] => (Touch::Dry, Polls::Once),
            ["--watch"] => (Touch::Post, Polls::Watch),
            ["--dry", "--watch"] | ["--watch", "--dry"] => (Touch::Dry, Polls::Watch),
            _ => return Err(usage("unknown arguments")),
        };
        Ok(Command::Live {
            touch,
            polls,
            instance,
        })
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
