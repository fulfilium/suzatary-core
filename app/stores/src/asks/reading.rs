//! The asks store as the box reads it: each ask with where it stands, which asks are due, and the
//! refusals a tab was told of.

use std::collections::BTreeMap;

use prodrome_dag::dag::Dag;
use prodrome_dag::registers::{Node, Stamp};
use prodrome_data::event::{Actor, Envelope, Hash};
use prodrome_data::fold::Product as _;
use prodrome_data::fold::sole::{One, Only, Whole};
use prodrome_data::literal::Datetime;
use prodrome_data::schema::Schema as _;
use suzatary_inbox::secretary::executor::Act;
use suzatary_store::receipt::Grounds;

use super::{Answer, Ask, AskEvent, Said};
use crate::stores::Kind;

/// One ask, as the store holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct Held {
    pub name: Hash,
    pub ask: Ask,
    pub at: Datetime,
    pub actor: Actor,
    pub standing: Standing,
}

/// Where an ask stands: the register of its outcome, which only climbs.
#[derive(Debug, Clone, PartialEq)]
pub enum Standing {
    /// No answer rests on it.
    Waiting,
    Answered(Answer),
    /// Two different answers stand beside each other; nothing is performed until the owner reads
    /// them.
    Conflict,
}

/// Every ask the nodes hold.
#[must_use]
pub fn read(nodes: &[Node<AskEvent>]) -> Vec<Held> {
    prodrome_dag::registers::fold(nodes)
        .entities()
        .filter_map(|(name, stream)| held(name, stream))
        .collect()
}

fn held(name: &Hash, stream: &[Stamp<AskEvent>]) -> Option<Held> {
    let (event, ask) = stream.iter().find_map(|stamp| match &*stamp.event {
        AskEvent::Entry(entry) => match entry.said() {
            Said::Asked(ask) => Some((&*stamp.event, ask)),
            Said::Answered(_) => None,
        },
        AskEvent::Refusal(_) => None,
    })?;
    let mut registers = One::<Whole<AskEvent>>::default();
    for stamp in stream {
        registers.join(stamp);
    }
    let answers: Vec<&Answer> = registers
        .reading(Only)
        .into_iter()
        .filter_map(|stamp| match &*stamp.event {
            AskEvent::Entry(entry) => match entry.said() {
                Said::Answered(answer) => Some(answer),
                Said::Asked(_) => None,
            },
            AskEvent::Refusal(_) => None,
        })
        .collect();
    let standing = match answers.split_first() {
        None => Standing::Waiting,
        Some((first, rest)) if rest.iter().all(|other| other == first) => {
            Standing::Answered((*first).clone())
        }
        Some(_) => Standing::Conflict,
    };
    Some(Held {
        name: *name,
        ask: ask.clone(),
        at: event.at(),
        actor: event.actor().clone(),
        standing,
    })
}

/// What a page draws of its asks: of the asks that say the same, the one asked last, by instant and
/// then by name, so asking again after a refusal is the person acting and the page reads that
/// asking alone. Each content is held once, in the order its first asking was read.
#[must_use]
pub fn latest(held: &[Held]) -> Vec<&Held> {
    let mut latest: Vec<&Held> = Vec::new();
    for held in held {
        match latest.iter_mut().find(|seen| seen.ask == held.ask) {
            Some(seen) if (held.at, &held.name) > (seen.at, &seen.name) => *seen = held,
            Some(_) => {}
            None => latest.push(held),
        }
    }
    latest
}

/// Whether the latest asking of `ask` waits for the box's answer, so asking it again is no new
/// asking.
#[must_use]
pub fn waits(held: &[Held], ask: &Ask) -> bool {
    latest(held)
        .into_iter()
        .any(|held| held.ask == *ask && held.standing == Standing::Waiting)
}

/// What reading the world an ask changes says of its effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// It stands already, whoever did it.
    Stands,
    Absent,
    /// The read failed: nothing is known.
    Unread,
}

/// What a pass over the asks does.
#[derive(Debug, Default)]
pub struct Due<'a> {
    /// Each ask no answer rests on, in the order asked, with what to do about it.
    pub acts: Vec<(&'a Held, Act<Answer>)>,
    /// Whether an ask waits on a read that failed, so the next pass is due soon.
    pub waiting: bool,
}

/// Which asks to perform, and which to answer by what the world already shows. An effect that
/// stands is never performed again, so a run that died after performing it and before it answered
/// writes the answer and nothing more.
#[must_use]
pub fn due(held: &[Held], look: impl Fn(&Held) -> Effect) -> Due<'_> {
    let mut waiting: Vec<&Held> = held
        .iter()
        .filter(|held| held.standing == Standing::Waiting)
        .collect();
    waiting.sort_by(|a, b| (a.at, &a.name).cmp(&(b.at, &b.name)));
    let mut due = Due::default();
    for held in waiting {
        match look(held) {
            Effect::Absent => due.acts.push((held, Act::Perform)),
            Effect::Stands => due.acts.push((held, Act::Record(Answer::Found))),
            Effect::Unread => due.waiting = true,
        }
    }
    due
}

/// Every request of `store` that `objects` refuse; two refusals of one join in name order, on
/// the first's grounds.
pub fn refusals<'a>(
    objects: impl IntoIterator<Item = (&'a Hash, &'a Envelope<AskEvent>)>,
    store: &Kind,
) -> BTreeMap<Hash, (Grounds, String)> {
    let mut named: BTreeMap<&Hash, (&Hash, &suzatary_store::receipt::Refused<Kind>)> =
        BTreeMap::new();
    for (name, envelope) in objects {
        if let Some(AskEvent::Refusal(refusal)) = envelope.event()
            && refusal.body().store == *store
        {
            named.insert(name, (refusal.key(), refusal.body()));
        }
    }
    let mut said: BTreeMap<Hash, (Grounds, String)> = BTreeMap::new();
    for (request, refused) in named.into_values() {
        said.entry(*request)
            .and_modify(|(_, reason)| {
                reason.push_str("; ");
                reason.push_str(&refused.reason);
            })
            .or_insert_with(|| (refused.grounds, refused.reason.clone()));
    }
    said
}

/// The keys that signed the change carrying the ask `name`: the door takes a tab's ask only
/// with a signature it trusts for the asking actor, so these are the devices that asked.
#[must_use]
pub fn signers(dag: &Dag<AskEvent>, name: &Hash) -> Vec<prodrome_data::sign::PublicKey> {
    let carrying: Vec<&Hash> = dag
        .objects()
        .iter()
        .filter(|(_, object)| {
            object
                .event()
                .is_some_and(|event| {
                    event.key() == name
                        && matches!(event, AskEvent::Entry(entry) if matches!(entry.said(), Said::Asked(_)))
                })
        })
        .map(|(carrier, _)| carrier)
        .collect();
    dag.objects()
        .values()
        .filter_map(|object| match object {
            Envelope::Signed(signed) if carrying.contains(&&signed.object) => {
                Some(signed.key.clone())
            }
            _ => None,
        })
        .collect()
}
