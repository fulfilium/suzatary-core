//! `suzatary todos migrate-costs`: it moves every chain of the instance from the form in which a
//! todo's effects say what it does to a goal to the form in which the todo costs the goal. The
//! events are `prodrome_reading::migrate`'s. Every chain is moved and checked in memory before the
//! first one is written, so a chain that cannot move leaves them all as they were. The release
//! after this one deletes the verb.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context as _, bail};
use prodrome_dag::sign::Secret;
use prodrome_data::event::{Envelope, Hash, TodoId, canonical_envelope, seal_hash};
use prodrome_data::instant::instant_of;
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_data::schema::both::{Both, Union};
use prodrome_data::schema::side::Side;
use prodrome_fpl::fpl::{Prodrome, Stores};
use prodrome_reading::groups::Plan as Priced;
use prodrome_reading::migrate::{self, Dropped, Migration, Then, ThenVocabulary, When};
use prodrome_reading::sides::Sided as _;
use prodrome_reading::view::{self, Read};
use prodrome_reading::work::Hand;
use prodrome_store::rewrite::{self, Act, Moved, Outcome, Plan};
use prodrome_store::store::{EventStore, MemoryStore, Replica as _, Sender};
use prodrome_term::definitions::{Definitions, DefinitionsVocabulary};
use suzatary_base::capability::Clock as _;
use suzatary_io_local::clock::SystemClock;
use suzatary_record::record::{ChainEvent, Record, Sides, TodoEvent, chain_vocabulary, stored};
use suzatary_signatures::chain_set::home;
use suzatary_signatures::signatures::{BoxKeys, Signers};
use suzatary_todo::undo::STORE_MOVED;

use super::super::todo::named;
use crate::instance::{ChainDir, Charted, Instance};

/// An event of a chain in the form before the move, or in either form.
type Old = Both<Then<Record>, Definitions>;
type OldStore = EventStore<Old, Untrusted>;

/// The keys that one chain's objects are signed with.
enum Keys {
    /// A public chain holds no signature: the right to push proves its writes.
    Public,
    /// The root signs the events that the move writes, because a chain's owner is trusted. Each
    /// key signs again what it signed.
    Private(BoxKeys),
}

/// One chain checked in memory, with what its move writes.
struct Checked {
    name: String,
    old: OldStore,
    /// The last objects of the store that was checked.
    tips: BTreeSet<Hash>,
    keys: Keys,
    plan: Plan,
    removed: usize,
    migration: Migration<Record>,
    /// The signatures, each by a key that the box does not hold, of objects that get a new name.
    lost: usize,
}

pub fn run(path: &Path, dry_run: bool) -> anyhow::Result<()> {
    let instance = Instance::open(path)?;
    let signers = instance.signers();
    let at = SystemClock.now();
    let chains: Vec<Checked> = instance
        .chains
        .iter()
        .map(|chain| {
            checked(chain, &signers, at)
                .with_context(|| format!("{}: no chain was written", chain.policy.name.as_str()))
        })
        .collect::<anyhow::Result<_>>()?;
    for chain in chains {
        print!("{}", told(&chain));
        if chain.still() {
            println!("{}: nothing to move", chain.name);
        } else if dry_run {
            println!(
                "{}: would write {} events and remove {} of the old form",
                chain.name,
                chain.migration.events.len(),
                chain.removed
            );
        } else {
            let (name, lost) = (chain.name.clone(), chain.lost);
            let wrote = chain.migration.events.len();
            let removed = chain.removed;
            if chain.old.tips()? != chain.tips {
                bail!(
                    "{name}: another program wrote to the store while the move was checked, so it was \
                     not written: stop the server and the timers, and run again"
                );
            }
            written(chain).with_context(|| {
                format!("{name}: the move stopped; put back the copy of this store, and run again")
            })?;
            println!("{name}: wrote {wrote} events and removed {removed} of the old form");
            if lost > 0 {
                println!("{name}: run `suzatary device sign-unsigned` to sign those writes again");
            }
        }
    }
    if dry_run {
        println!(
            "nothing was written: before the move, stop the server and the timers and copy each store"
        );
    }
    Ok(())
}

impl Checked {
    /// Whether the chain is in the new form already.
    fn still(&self) -> bool {
        self.removed == 0 && self.migration.events.is_empty()
    }
}

impl Keys {
    fn of(chain: &ChainDir, signers: &Signers) -> anyhow::Result<Keys> {
        match (&chain.charter, signers) {
            (Charted::Public(_), _) => Ok(Keys::Public),
            (Charted::Private, Signers::Missing(why)) => bail!("{why}"),
            (Charted::Private, Signers::Held(keys)) => Ok(Keys::Private(keys.clone())),
        }
    }

    fn held(&self) -> rewrite::Signers {
        match self {
            Keys::Public => rewrite::Signers::default(),
            Keys::Private(keys) => [keys.root(), keys.agent()]
                .map(|key| Secret::clone(key))
                .into_iter()
                .collect(),
        }
    }
}

/// The move of `chain` at `at`, run in memory, and refused where a todo would read another level.
fn checked(chain: &ChainDir, signers: &Signers, at: Datetime) -> anyhow::Result<Checked> {
    let untrusted = &chain.policy.untrusted;
    let keys = Keys::of(chain, signers)?;
    let vocabulary = Union::new(ThenVocabulary::default(), DefinitionsVocabulary::default())
        .map_err(|collision| anyhow::anyhow!("{collision}"))?;
    let old: OldStore = EventStore::at(chain.events.clone(), untrusted.clone(), vocabulary);
    let tips = old.tips()?;
    let dag = old.dag()?;
    let nodes = dag.nodes()?;
    let effects: Vec<_> = nodes
        .iter()
        .filter(|node| {
            matches!(
                node.event().map(Both::side),
                Some(Side::Left(Then::Effects(_)))
            )
        })
        .map(|node| (*node.name(), Act::Leave))
        .collect();
    let removed = effects.len();
    let plan: Plan = effects.into_iter().collect();
    let moved = rewrite::dry_run(&old, &plan, Old::clone, &keys.held())?;
    let lost = lost(&old, &moved)?;

    let bare = rewrite::rewritten(&dag, &plan, Old::clone, &keys.held())?;
    let trial = MemoryStore::over(chain_vocabulary(), bare.tips(), |name| bare.print(name))?;
    let bare = trial.held()?.dag;
    let own = home(&bare)
        .map_err(|several| anyhow::anyhow!("the store holds {several} histories"))?
        .map_or(Prodrome::Legacy, Prodrome::Genesis);
    let sides = ChainEvent::sides(bare.nodes()?);
    let read = read(&sides, at, untrusted)?;
    let now = instant_of(at);
    let actor = named(chain, None)?;
    let hand = Hand {
        store: &own,
        at,
        actor: &actor,
        note: STORE_MOVED,
    };
    let before = migrate::before(nodes, &sides.0, now, untrusted);
    let migration = migrate::migrate(&read.entries, &read.set, before, hand)?;

    for event in &migration.events {
        trial.append(stored(event.clone()))?;
    }
    let after = ChainEvent::sides(trial.held()?.dag.nodes()?);
    let after = self::read(&after, at, untrusted)?;
    let after = Priced::read_unpriced(&after.entries, now, &after.set)?;
    let differ: Vec<&str> = migration
        .differ(&after, &own)
        .into_iter()
        .map(TodoId::as_str)
        .collect();
    if !differ.is_empty() {
        bail!(
            "these todos would read another level than before, which is a fault of this verb: {}",
            differ.join(", ")
        );
    }
    Ok(Checked {
        name: chain.policy.name.as_str().to_owned(),
        old,
        tips,
        keys,
        plan,
        removed,
        migration,
        lost,
    })
}

fn read(sides: &Sides, at: Datetime, untrusted: &Untrusted) -> anyhow::Result<Read<TodoEvent>> {
    Ok(view::read_with(
        &sides.0,
        &sides.1,
        at,
        untrusted,
        &Stores::new(),
    )?)
}

/// How many signatures the move leaves out while what they signed stays under a new name.
fn lost(old: &OldStore, moved: &Moved) -> anyhow::Result<usize> {
    let mut lost = 0;
    for (name, outcome) in moved.iter() {
        if *outcome == Outcome::Left
            && let Envelope::Signed(signed) = old.load(name)?
            && matches!(moved.get(&signed.object), Some(Outcome::Renamed(_)))
        {
            lost += 1;
        }
    }
    Ok(lost)
}

/// Write the move: its events, a signature of each, and then the store without the old form.
fn written(chain: Checked) -> anyhow::Result<()> {
    let events = chain.migration.events.into_iter();
    let names = chain
        .old
        .append_all(events.map(|event| Both::of(Side::Left(Then::Todo(Box::new(event))))))
        .map_err(|stopped| stopped.why)?;
    match &chain.keys {
        Keys::Public => {}
        Keys::Private(keys) => {
            for name in names {
                let signed = Envelope::<Old>::Signed(keys.root().sign(&name));
                let hash = seal_hash(&signed);
                let print = BTreeMap::from([(hash, canonical_envelope(&signed))]);
                chain.old.adopt_objects(&print, &hash, Sender::Keeper)?;
            }
        }
    }
    rewrite::rewrite(&chain.old, &chain.plan, Old::clone, &chain.keys.held())?;
    Ok(())
}

/// What the owner reads of one chain's move: a line for each level that changes, for each part of
/// the old form that has no place in the new one, and for the signatures lost.
fn told(chain: &Checked) -> String {
    let (name, migration) = (&chain.name, &chain.migration);
    let smaller = migration
        .smaller
        .iter()
        .map(|(goal, level)| format!("its todos cost {goal} less, and it stays at {level:.3}"));
    let changed = migration.changed.iter().map(|changed| {
        let when = match changed.when {
            When::Done => "done",
            When::Missed => "missed",
        };
        format!(
            "{} with {} {when}: {:.3} -> {:.3}",
            changed.goal, changed.todo, changed.before, changed.after
        )
    });
    let dropped = migration.dropped.iter().map(|dropped| match dropped {
        Dropped::Deadline(todo) => format!(
            "the deadline of {todo} is dropped: give it again with `suzatary todo update {todo} \
             --due <day>`"
        ),
        Dropped::Todo(_) | Dropped::Goal { .. } | Dropped::NoGain { .. } | Dropped::Still(_) => {
            dropped.to_string()
        }
    });
    let lost = (chain.lost > 0).then(|| {
        format!(
            "{} writes lose the signature of a device, whose key is not here",
            chain.lost
        )
    });
    smaller
        .chain(changed)
        .chain(dropped)
        .chain(lost)
        .map(|line| format!("{name}: {line}\n"))
        .collect::<Vec<_>>()
        .concat()
}
