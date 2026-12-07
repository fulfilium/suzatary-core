//! What `train` was asked to do, parsed once from its arguments.

use crate::live::{Polls, Touch};
use crate::{Error, Half, Seen};

pub(crate) const USAGE: &str = "usage: train table read <commit> --half tree|live [--full]
       train nightly
       train live [--dry] [--watch]
       train live --ruleset [--timeout <minutes>]
       train admit <pr> <commit>
       train release
       train failing <half> <commit> [--steps | --scenes | --logs]
       train locked <verb> -- <command>...
       train context [--repo <dir>] [files [<unit>] | external <name> <dir> | order <unit> [<cut>]]";

/// What `failing` prints of a red half.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Says {
    Lines,
    Steps,
    Scenes,
    /// The files that hold them.
    Logs,
}

/// One verb of the tool, its arguments parsed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Command {
    /// The context budget of the repository at `repo`.
    Context {
        repo: std::path::PathBuf,
        act: crate::context::Act,
    },
    /// One word on stdout: the reading of `half` of the commit's tree.
    Read {
        commit: String,
        half: Half,
        seen: Seen,
    },
    Nightly,
    /// The release of origin/master, cut in a clone of the public repository.
    Release,
    /// What a red half's logs say, on stdout: the lines to show, or the names, one to a line.
    Failing {
        half: Half,
        commit: String,
        says: Says,
    },
    Live {
        touch: Touch,
        polls: Polls,
    },
    Admit {
        pr: u32,
        commit: crate::oid::Oid,
    },
    Ruleset {
        timeout: Option<u64>,
    },
    /// A command of `train.sh` run under the train's lock.
    Locked {
        verb: String,
        command: Vec<String>,
    },
}

fn usage(why: &str) -> Error {
    Error::Usage(format!("{why}\n{USAGE}"))
}

impl Command {
    pub fn parse(args: &[String]) -> Result<Command, Error> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        match words[..] {
            ["table", "read", commit, "--half", half] => Ok(Command::Read {
                commit: commit.to_owned(),
                half: Half::parse(half)?,
                seen: Seen::Any,
            }),
            ["table", "read", commit, "--half", half, "--full"]
            | ["table", "read", commit, "--full", "--half", half] => Ok(Command::Read {
                commit: commit.to_owned(),
                half: Half::parse(half)?,
                seen: Seen::Full,
            }),
            ["nightly"] => Ok(Command::Nightly),
            ["release"] => Ok(Command::Release),
            ["failing", half, commit, ref rest @ ..] => Ok(Command::Failing {
                half: Half::parse(half)?,
                commit: commit.to_owned(),
                says: match rest {
                    [] => Says::Lines,
                    ["--steps"] => Says::Steps,
                    ["--scenes"] => Says::Scenes,
                    ["--logs"] => Says::Logs,
                    _ => return Err(usage("unknown arguments")),
                },
            }),
            ["live", "--ruleset"] => Ok(Command::Ruleset { timeout: None }),
            ["live", "--ruleset", "--timeout", minutes] => match minutes.parse() {
                Ok(minutes) => Ok(Command::Ruleset {
                    timeout: Some(minutes),
                }),
                Err(_) => Err(usage(&format!("\"{minutes}\" is not a number of minutes"))),
            },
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
            ["locked", verb, "--", ref command @ ..] if !command.is_empty() => {
                Ok(Command::Locked {
                    verb: verb.to_owned(),
                    command: command.iter().map(|word| (*word).to_owned()).collect(),
                })
            }
            _ => Err(usage("unknown arguments")),
        }
    }

    /// `--dry` and `--watch`, each at most once, in either order.
    fn live(words: &[&str]) -> Result<Command, Error> {
        let (touch, polls) = match words {
            [] => (Touch::Post, Polls::Once),
            ["--dry"] => (Touch::Dry, Polls::Once),
            ["--watch"] => (Touch::Post, Polls::Watch),
            ["--dry", "--watch"] | ["--watch", "--dry"] => (Touch::Dry, Polls::Watch),
            _ => return Err(usage("unknown arguments")),
        };
        Ok(Command::Live { touch, polls })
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
