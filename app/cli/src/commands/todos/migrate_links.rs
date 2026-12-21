//! `suzatary todos migrate-links`: the Prodrome's writer of links, run through the core's signed
//! write, so a chain whose actors hold keys takes the events. Everything it decides is
//! `prodrome_reading::link`'s.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::bail;
use prodrome_data::event::TodoId;
use prodrome_data::instant::instant_of;
use prodrome_reading::groups::in_force;
use prodrome_reading::link::{DEFAULT_PERCENT, cleared, costs, link, movers};
use prodrome_todo::group::Group;
use suzatary_api::authored::Written;
use suzatary_base::refusal::Refusal;
use suzatary_record::record::{Sides, TodoEvent};
use suzatary_signatures::believed::Preview;
use suzatary_store::store::Reads as _;

use super::super::todo::{named, writer, written_silently};
use crate::instance::{ChainDir, Instance};

const NOTE: &str = "migrate effects to links";

/// What the one write read before it wrote.
struct Before {
    moves: usize,
    movers: usize,
    goals: BTreeSet<TodoId>,
    written: usize,
    kept: usize,
    defaulted: usize,
}

/// Replace the effects of every todo of `--chain` by links, in one signed write, and print counts.
pub fn run(path: &Path, chain: Option<&str>, actor: Option<&str>) -> anyhow::Result<()> {
    let Some(name) = chain else {
        bail!("migrate-links writes one chain: name it with --chain");
    };
    let instance = Instance::open(path)?;
    let chain = instance.chain(Some(name))?;
    let keys = instance.signers();
    let actor = named(chain, actor)?;
    let mut before = None;
    let mut at = None;
    written_silently(chain, &keys, &actor, |sides, now| {
        at = Some(now);
        let (written, read) = spelled(chain, sides, now, &actor)?;
        before = Some(read);
        Ok(written)
    })?;
    let (Some(before), Some(at)) = (before, at) else {
        bail!("the write ran no spell");
    };
    let store = writer(chain, &keys, &actor)?;
    let preview = Preview::of(store.objects()?)?;
    let after = prodrome_reading::view::entries(
        &preview.sides().0,
        &preview.sides().1,
        at,
        &chain.policy.untrusted,
    )?;
    let now = instant_of(at);
    let goals: Vec<Group> = after
        .iter()
        .filter_map(|entry| Group::of_term(in_force(entry.spec(), now)))
        .collect();
    let linked: BTreeSet<&TodoId> = goals
        .iter()
        .flat_map(|group| group.edges().iter().map(|edge| edge.member.todo()))
        .collect();
    let effects_after = after
        .iter()
        .filter(|entry| {
            entry
                .reading
                .effects
                .iter()
                .any(|effects| !effects.situations().is_empty())
        })
        .count();
    println!(
        "moves in force {}\nlinks written {}\ntodos with effects before {}\ntodos linked after {}\neffects in force after {effects_after}\ngoals before {}\ngoals after {}\nown courses kept {}\ntodos given the default {DEFAULT_PERCENT} {}\ngoals with a judged row {}",
        before.moves,
        before.written,
        before.movers,
        linked.len(),
        before.goals.len(),
        goals.len(),
        before.kept,
        before.defaulted,
        goals
            .iter()
            .filter(|group| group.judged().is_some())
            .count(),
    );
    Ok(())
}

/// The events of the whole migration and what the chain held before it, or the refusal that
/// writes nothing.
fn spelled(
    chain: &ChainDir,
    sides: &Sides,
    at: suzatary_base::capability::Datetime,
    actor: &str,
) -> Result<(Written, Before), Refusal> {
    let refused = |why: String| Refusal::bad_request(why);
    let rows = prodrome_reading::view::entries(&sides.0, &sides.1, at, &chain.policy.untrusted)
        .map_err(|error| refused(error.to_string()))?;
    let movers = movers(&rows);
    let costs = costs(&movers);
    if costs > 0 {
        return Err(refused(format!(
            "the chain holds {costs} cost moves (AtMost), and a cost has no link: nothing was written"
        )));
    }
    let links =
        link(&rows, at, actor, NOTE, &movers).map_err(|error| refused(error.to_string()))?;
    let clearing = cleared(&movers, at, actor, NOTE).map_err(|error| refused(error.to_string()))?;
    let (written, kept, defaulted) = (links.written, links.kept, links.defaulted);
    let mut events: Vec<TodoEvent> = links.events.into_iter().chain(clearing).collect();
    if events.is_empty() {
        return Err(refused(
            "no todo has effects: nothing was written".to_owned(),
        ));
    }
    let event = events.remove(0);
    let now = instant_of(at);
    let goals = rows
        .iter()
        .filter_map(|entry| Group::of_term(in_force(entry.spec(), now)).map(|_| entry.key.clone()))
        .chain(
            movers
                .iter()
                .flat_map(|mover| mover.effects.situations())
                .cloned(),
        )
        .collect();
    Ok((
        Written {
            todo: event.todo().as_str().to_owned(),
            event,
            follows: events,
        },
        Before {
            moves: movers
                .iter()
                .map(|mover| mover.effects.situations().len())
                .sum(),
            movers: movers.len(),
            goals,
            written,
            kept,
            defaulted,
        },
    ))
}
