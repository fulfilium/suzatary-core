//! `suzatary todos migrate-links`: the Prodrome's writer of links, run through the core's signed
//! write, so a chain whose actors hold keys takes the events. Everything it decides is
//! `prodrome_reading::link`'s.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::bail;
use prodrome_data::event::TodoId;
use prodrome_data::instant::instant_of;
use prodrome_data::moves::{Bound, Move};
use prodrome_reading::groups::in_force;
use prodrome_reading::link::{DEFAULT_PERCENT, Mover, cleared, costs, link, movers};
use prodrome_todo::event::Effects;
use prodrome_todo::group::Group;
use suzatary_api::authored::Written;
use suzatary_base::refusal::Refusal;
use suzatary_record::record::{Sides, TodoEvent};
use suzatary_signatures::believed::Preview;
use suzatary_store::store::Reads as _;

use super::super::todo::{named, writer, written_silently};
use crate::instance::{ChainDir, Instance};

const NOTE: &str = "migrate effects to links";

/// What a cost move (`AtMost`) does to the migration: it has no link.
#[derive(Clone, Copy)]
pub enum OnCosts {
    Refuse,
    Drop,
}

/// What the one write read before it wrote.
struct Before {
    moves: usize,
    movers: usize,
    goals: BTreeSet<TodoId>,
    written: usize,
    kept: usize,
    defaulted: usize,
    dropped: usize,
}

/// Replace the effects of every todo of `--chain` by links, in one signed write, and print counts.
pub fn run(
    path: &Path,
    chain: Option<&str>,
    actor: Option<&str>,
    on_costs: OnCosts,
) -> anyhow::Result<()> {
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
        let (written, read) = spelled(chain, sides, now, &actor, on_costs)?;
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
        "moves in force {}\nlinks written {}\ntodos with effects before {}\ntodos linked after {}\neffects in force after {effects_after}\ngoals before {}\ngoals after {}\nown courses kept {}\ntodos given the default {DEFAULT_PERCENT} {}\ngoals with a judged row {}\ncost moves dropped {}",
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
        before.dropped,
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
    on_costs: OnCosts,
) -> Result<(Written, Before), Refusal> {
    let refused = |why: String| Refusal::bad_request(why);
    let rows = prodrome_reading::view::entries(&sides.0, &sides.1, at, &chain.policy.untrusted)
        .map_err(|error| refused(error.to_string()))?;
    let movers = movers(&rows);
    let dropped = costs(&movers);
    let linking = match (dropped, on_costs) {
        (0, _) => None,
        (_, OnCosts::Drop) => Some(without_costs(&movers)),
        (dropped, OnCosts::Refuse) => {
            return Err(refused(format!(
                "the chain holds {dropped} cost moves (AtMost), and a cost has no link: nothing was written"
            )));
        }
    };
    let links = link(
        &rows,
        at,
        actor,
        NOTE,
        linking.as_deref().unwrap_or(&movers),
    )
    .map_err(|error| refused(error.to_string()))?;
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
            dropped,
        },
    ))
}

/// The movers with every cost move removed; a mover left with no move is left out.
fn without_costs(movers: &[Mover]) -> Vec<Mover> {
    let gain = |mv: &Move| !matches!(mv.bound, Bound::AtMost { .. });
    movers
        .iter()
        .filter_map(|mover| {
            let effects = match &mover.effects {
                Effects::Open { moves } => Effects::Open {
                    moves: moves
                        .iter()
                        .filter(|(_, mv)| gain(mv))
                        .map(|(goal, mv)| (goal.clone(), *mv))
                        .collect(),
                },
                Effects::Due { deadline, moves } => Effects::Due {
                    deadline: *deadline,
                    moves: moves
                        .iter()
                        .filter(|(_, outcome)| gain(&outcome.done()))
                        .map(|(goal, outcome)| (goal.clone(), *outcome))
                        .collect(),
                },
            };
            (!effects.situations().is_empty()).then(|| Mover {
                todo: mover.todo.clone(),
                effects,
            })
        })
        .collect()
}
