//! `suzatary situation`: a fact of the store with a level and no price, declared and set.

use std::path::Path;

use clap::Subcommand;
use suzatary_api::authored::{self, Levelling, Situating};
use suzatary_record::level::Level;

use super::todo::{named, written_by};
use crate::instance::Instance;

#[derive(Debug, clap::Args)]
pub struct Args {
    #[command(subcommand)]
    action: Action,
    /// The chain this act touches; absent is the instance file's first.
    #[arg(long, global = true, value_name = "NAME")]
    chain: Option<String>,
}

#[derive(Debug, Subcommand)]
enum Action {
    /// Declare a situation, and name it as a member of a component in the same act.
    Add {
        /// The id, 3-64 lowercase letters and digits starting with a letter.
        id: String,
        /// The title, as Typst markup.
        #[arg(long)]
        body: String,
        /// How the state is now, from 0 to 1: low is urgent.
        #[arg(long, value_parser = level)]
        level: Level,
        /// Why the level is what it is, in one sentence.
        #[arg(long)]
        why: String,
        /// The component that holds it.
        #[arg(long)]
        component: Option<String>,
        /// Who is writing; the chain's owner when absent.
        #[arg(long)]
        actor: Option<String>,
    },
    /// Set a situation's level.
    Set {
        /// The situation.
        id: String,
        /// How the state is now, from 0 to 1: low is urgent.
        #[arg(value_parser = level)]
        level: Level,
        /// Why the level moved, in one sentence.
        #[arg(long)]
        why: String,
        /// Who is writing; the chain's owner when absent.
        #[arg(long)]
        actor: Option<String>,
    },
}

fn level(text: &str) -> Result<Level, String> {
    let number: f64 = text.parse().map_err(|e| format!("{text:?}: {e}"))?;
    Level::new(number).map_err(|refusal| refusal.message().to_owned())
}

pub fn run(path: &Path, args: Args) -> anyhow::Result<()> {
    let instance = &Instance::open(path)?;
    let chain = instance.chain(args.chain.as_deref())?;
    let keys = &instance.signers();
    match args.action {
        Action::Add {
            id,
            body,
            level,
            why,
            component,
            actor,
        } => {
            let actor = named(chain, actor.as_deref())?;
            let new = Situating {
                id: Some(id),
                title: body,
                level,
                why,
                component,
            };
            written_by(chain, keys, &actor, |sides, now| {
                authored::add_situation(
                    sides,
                    &new,
                    now,
                    &actor,
                    super::todo::writing(instance, chain),
                    &suzatary_io_typeset::typeset::Closed::this_binary(),
                )
            })
        }
        Action::Set {
            id,
            level,
            why,
            actor,
        } => {
            let actor = named(chain, actor.as_deref())?;
            written_by(chain, keys, &actor, |sides, now| {
                authored::set_level(
                    sides,
                    &Levelling {
                        todo: id.clone(),
                        level: level.clone(),
                        why: why.clone(),
                    },
                    now,
                    &actor,
                    super::todo::writing(instance, chain),
                    &suzatary_io_typeset::typeset::Closed::this_binary(),
                )
            })
        }
    }
}
