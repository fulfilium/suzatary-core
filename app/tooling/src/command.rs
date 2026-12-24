//! What `train` was asked to do, parsed once from its arguments.

use crate::Error;
use crate::core_settings::Touch;
use crate::unserved::Mode;

pub(crate) const USAGE: &str = "usage: train nightly [--instance <file>]
       train data-tree
       train core-settings [--dry] [<owner>/<repo>]
       train cache-unserved closure|list <in> <dir>
       train adopt-signatures
       train data-push [--repo <dir>] [--instance <file>] dry [--with <program>] | commit <message>
       train deploy <rev> [--instance <file>] [--flake <file>] [--ref <branch>]
       train release
       train merge-gate [--full|--nightly] [--no-live|--only-live] [--steps <a,b>] | --list | --affected <rev> [...]
       train context [--repo <dir>] [files [<unit>] | external <name> <dir> | order <unit> [<cut>]]";

/// One verb of the tool, its arguments parsed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Command {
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
