//! `suzatary todos migrate-work`: the Prodrome's migration of the links, run through the core's
//! signed write, so a chain whose actors hold keys takes the events. Everything it decides is
//! `prodrome_reading::migrate`'s.

use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context as _, bail};
use prodrome_data::level::Level;
use prodrome_fpl::fpl::Stores;
use prodrome_reading::migrate::{Migrated, Refused, migrate};
use prodrome_reading::view;
use suzatary_api::authored::Written;
use suzatary_base::refusal::Refusal;
use suzatary_record::record::{Record, Sides, TodoEvent};

use super::super::todo::{named, written_silently};
use crate::instance::{ChainDir, Instance};

const NOTE: &str = "move the links to the todos";

/// Append the events of the migration of `chain`, and print what the library counted.
pub fn run(
    path: &Path,
    chain: Option<&str>,
    levels: Option<&Path>,
    actor: Option<&str>,
) -> anyhow::Result<()> {
    let Some(name) = chain else {
        bail!("migrate-work writes one chain: name it with --chain");
    };
    let levels = levels.map(stated).transpose()?.unwrap_or_default();
    let instance = Instance::open(path)?;
    let chain = instance.chain(Some(name))?;
    let keys = instance.signers();
    let actor = named(chain, actor)?;
    let mut said = String::new();
    written_silently(chain, &keys, &actor, |sides, now| {
        let mut migrated = migrated(chain, sides, now, &actor, levels)?;
        let mut events: VecDeque<TodoEvent> = std::mem::take(&mut migrated.events).into();
        let Some(event) = events.pop_front() else {
            return Err(Refusal::bad_request("the store holds no link to move"));
        };
        said = counts(&migrated);
        Ok(Written {
            todo: event.todo().as_str().to_owned(),
            event,
            follows: events.into(),
        })
    })?;
    println!("{said}");
    Ok(())
}

/// The levels of the file at `path`: one `GOAL<TODO LEVEL` on each line.
fn stated(path: &Path) -> anyhow::Result<BTreeMap<String, Level>> {
    std::fs::read_to_string(path)
        .with_context(|| format!("reading {}", path.display()))?
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let refused = || format!("--levels: {line:?} is not GOAL<TODO LEVEL");
            let (link, level) = line.trim().rsplit_once(' ').with_context(refused)?;
            let level = level.parse().with_context(refused)?;
            Ok((
                link.trim().to_owned(),
                Level::new(level).with_context(refused)?,
            ))
        })
        .collect()
}

fn migrated(
    chain: &ChainDir,
    sides: &Sides,
    now: suzatary_base::capability::Datetime,
    actor: &str,
    levels: BTreeMap<String, Level>,
) -> Result<Migrated<Record>, Refusal> {
    let untrusted = &chain.policy.untrusted;
    let refused = |why: String| Refusal::bad_request(format!("{why}: nothing was written"));
    let read = view::read_with(&sides.0, &sides.1, now, untrusted, &Stores::new())
        .map_err(|error| refused(error.to_string()))?;
    migrate(
        &sides.0,
        &read.entries,
        &read.set,
        untrusted,
        now,
        actor,
        NOTE,
        levels,
    )
    .map_err(|why| match why {
        Refused::Unstated(links) => refused(format!(
            "{} links state no gain of their goal. Give the level that each goal has with the \
             todo done, as GOAL<TODO LEVEL on one line of the file of --levels:\n{}\n",
            links.len(),
            links.join("\n")
        )),
        other => refused(other.to_string()),
    })
}

fn counts(migrated: &Migrated<Record>) -> String {
    let named = [
        (
            "links with the offset 1 whose todo is open",
            &migrated.left_open,
        ),
        (
            "links with no missed level, written with the level of the goal",
            &migrated.assumed,
        ),
        ("links not decided", &migrated.undecided),
    ];
    let mut said = format!(
        "goals given their own reading {}\ngoals given their links back {}\nlinks written \
         {}\nfunctions ended {}\nlinks with the offset 1, not written {}",
        migrated.own, migrated.restored, migrated.written, migrated.ended, migrated.left_out
    );
    for (what, links) in named {
        let _ = write!(said, "\n{what} {}", links.len());
        for link in links {
            let _ = write!(said, "\n  {link}");
        }
    }
    said
}
