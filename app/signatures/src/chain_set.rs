//! The todo chains as one set of prodromes (design §6.3.1, SPEC law 41), each member keyed by its
//! writers' genesis and read under its own policy. Every price goes through this one set, so a
//! row and the proposal that serves it are one number.
//!
//! A chain that does not read is held as that failure: a reference into it reads `∅`, and no
//! other member's price moves.
//!
//! The Prodrome's `fold::stores` takes one policy and leaves out the legacy prodrome, so each
//! member is keyed here as `nest::Set` keys it, by `Dag::geneses`.

mod read;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, PoisonError};

use prodrome_dag::dag::Dag;
use prodrome_dag::registers;
use prodrome_data::event::Hash;
use prodrome_data::instant::Instant;
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::{self, Prodrome, Stores};
use prodrome_fpl::observe::{self, NextChange, Observation};
use prodrome_reading::fold;
use prodrome_reading::view::Price;

pub use read::Read;

/// A member's reading at one instant; `None` for a chain nothing has begun.
pub type Reading = Result<Option<(Hash, fpl::Member)>, NotAMember>;

/// One chain's last reading, kept with its instant; hold it beside exactly the objects it read.
#[derive(Debug, Default)]
pub struct Remembered(Mutex<Option<(Datetime, Reading)>>);

impl Remembered {
    pub fn reading(&self, held: Held<'_>, at: Datetime) -> Reading {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((when, reading)) = kept.as_ref()
            && *when == at
        {
            return reading.clone();
        }
        let read = reading(held, at);
        *kept = Some((at, read.clone()));
        read
    }
}

/// [`fold::member`] of the prodrome `held`'s writers append to.
pub fn reading(held: Held<'_>, at: Datetime) -> Reading {
    let Some(genesis) =
        home(held.dag).map_err(|several| NotAMember::Several(held.name.clone(), several))?
    else {
        return Ok(None);
    };
    let folded = registers::fold(&held.sides.0);
    let Some(prodrome) = folded.prodromes().get(&held.dag.key(&genesis)) else {
        return Ok(None);
    };
    // `fold::member` refuses only functions no admitted object writes: the objects do not read.
    fold::member(prodrome, fpl::instant_of(at), held.untrusted)
        .map(|member| Some((genesis, member)))
        .map_err(|failed| NotAMember::Unread(held.name.clone(), failed.to_string()))
}

use suzatary_base::chains::ChainName;
use suzatary_base::tree::stores_named;
use suzatary_record::record::{ChainEvent, Entry, Sides};

/// The todo chains read as one set at one instant.
#[derive(Debug, Clone)]
pub struct ChainSet<'a> {
    at: Datetime,
    stores: Stores,
    members: BTreeMap<ChainName, Member<'a>>,
    /// Which chain's reading `stores` holds for each genesis: two chains that begin with one
    /// genesis are one prodrome, and the one held last is the member a reference reads.
    owners: BTreeMap<Hash, ChainName>,
    /// The own reading of each chain whose genesis another chain held later, which its rows read.
    displaced: BTreeMap<ChainName, (Hash, fpl::Member)>,
}

/// A `Failed` chain's rows still read, at its own prices.
#[derive(Debug, Clone)]
enum Member<'a> {
    Priced(Held<'a>),
    Failed(Held<'a>, NotAMember),
    Unread(NotAMember),
}

impl<'a> Member<'a> {
    fn held(&self) -> Result<&Held<'a>, &NotAMember> {
        match self {
            Member::Priced(held) | Member::Failed(held, _) => Ok(held),
            Member::Unread(why) => Err(why),
        }
    }

    fn failure(&self) -> Option<&NotAMember> {
        match self {
            Member::Priced(_) => None,
            Member::Failed(_, why) | Member::Unread(why) => Some(why),
        }
    }
}

/// One chain as the set holds it.
#[derive(Debug, Clone, Copy)]
pub struct Held<'a> {
    pub name: &'a ChainName,
    pub dag: &'a Dag<ChainEvent>,
    /// The todo side of the same objects in causal order, and the bodies they define.
    pub sides: &'a Sides,
    pub untrusted: &'a Untrusted,
}

impl Held<'_> {
    /// The set's `stores` with `member` as the reading of `genesis`, calling its own bodies.
    fn priced(&self, stores: Stores, genesis: &Hash, member: fpl::Member) -> Stores {
        let key = Prodrome::Genesis(*genesis);
        let bodies = self.sides.1.get(&key).cloned().unwrap_or_default();
        stores.defining(key.clone(), bodies).with(key, member)
    }
}

/// Why a chain is no member, so a reference into it reads `∅`.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum NotAMember {
    #[error("the chain {0} does not read: {1}")]
    Unread(ChainName, String),
    #[error("the chain {0} holds {1} geneses; a chain is one prodrome")]
    Several(ChainName, usize),
    #[error("no chain named {0} is held")]
    Absent(ChainName),
}

impl NotAMember {
    #[must_use]
    pub fn chain(&self) -> &ChainName {
        match self {
            NotAMember::Unread(chain, _)
            | NotAMember::Several(chain, _)
            | NotAMember::Absent(chain) => chain,
        }
    }
}

/// The prodrome a chain's writers append to; the writer and the set both ask this, so they agree.
///
/// # Errors
/// The number of geneses, where there are several.
pub fn home(dag: &Dag<ChainEvent>) -> Result<Option<Hash>, usize> {
    let geneses = dag.geneses();
    match geneses.len() {
        0 | 1 => Ok(geneses.into_iter().next()),
        several => Err(several),
    }
}

/// The row as a node of the member of `stores` that prices it: a row of the legacy chain is a node
/// of the chain's home.
fn node_of<'s>(
    stores: &'s Stores,
    row: &Entry,
    home: Option<&Hash>,
) -> Option<(fpl::Node, &'s fpl::Member)> {
    let prodrome = Prodrome::Genesis(*row.genesis.as_ref().or(home)?);
    let member = stores.member(&prodrome)?;
    Some((fpl::Node::new(prodrome, row.key.as_str()), member))
}

/// [`home`], or none for several geneses; [`ChainSet::failures`] still names that failure. The
/// one reading of the home for a caller that holds a dag.
pub fn home_of(dag: &Dag<ChainEvent>) -> Option<Hash> {
    home(dag).unwrap_or(None)
}

impl<'a> ChainSet<'a> {
    #[must_use]
    pub fn new(at: Datetime) -> ChainSet<'a> {
        ChainSet {
            at,
            stores: Stores::new(),
            members: BTreeMap::new(),
            owners: BTreeMap::new(),
            displaced: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn read(chains: impl IntoIterator<Item = Held<'a>>, at: Datetime) -> ChainSet<'a> {
        chains.into_iter().fold(ChainSet::new(at), ChainSet::hold)
    }

    /// Never refused: a chain whose reading fails is held as that failure.
    #[must_use]
    pub fn hold(self, held: Held<'a>) -> ChainSet<'a> {
        let read = reading(held, self.at);
        self.hold_as(held, read)
    }

    #[must_use]
    pub fn hold_remembered(self, held: Held<'a>, remembered: &Remembered) -> ChainSet<'a> {
        let read = remembered.reading(held, self.at);
        self.hold_as(held, read)
    }

    fn hold_as(mut self, held: Held<'a>, read: Reading) -> ChainSet<'a> {
        let member = match read {
            Ok(Some((genesis, member))) => {
                self.displaced.remove(held.name);
                let key = Prodrome::Genesis(genesis);
                if let Some(owner) = self.owners.insert(genesis, held.name.clone())
                    && owner != *held.name
                    && let Some(earlier) = self.stores.member(&key)
                {
                    self.displaced.insert(owner, (genesis, earlier.clone()));
                }
                self.stores = held
                    .priced(std::mem::take(&mut self.stores), &genesis, member)
                    .named(held.name.as_str(), genesis);
                Member::Priced(held)
            }
            Ok(None) => Member::Priced(held),
            Err(failure) => Member::Failed(held, failure),
        };
        self.members.insert(held.name.clone(), member);
        self
    }

    #[must_use]
    pub fn fail(mut self, name: &ChainName, why: impl Into<String>) -> ChainSet<'a> {
        self.members.insert(
            name.clone(),
            Member::Unread(NotAMember::Unread(name.clone(), why.into())),
        );
        self
    }

    #[must_use]
    pub fn stores(&self) -> &Stores {
        &self.stores
    }

    #[must_use]
    pub fn into_stores(self) -> Stores {
        self.stores
    }

    #[must_use]
    pub fn at(&self) -> Datetime {
        self.at
    }

    #[must_use]
    pub fn instant(&self) -> Instant {
        fpl::instant_of(self.at)
    }

    pub fn held(&self, name: &ChainName) -> Result<&Held<'a>, NotAMember> {
        self.members
            .get(name)
            .ok_or_else(|| NotAMember::Absent(name.clone()))?
            .held()
            .map_err(Clone::clone)
    }

    /// The heads of each chain the set read, which a fold of any one of them priced through.
    pub fn read_heads(&self) -> impl Iterator<Item = (&ChainName, BTreeSet<Hash>)> {
        self.members
            .iter()
            .filter_map(|(name, member)| Some((name, member.held().ok()?.dag.tips())))
    }

    #[must_use]
    pub fn failed(&self) -> Vec<crate::wire::signatures::FailedChain> {
        self.failures()
            .map(|failure| crate::wire::signatures::FailedChain {
                chain: failure.chain().to_string(),
                why: failure.to_string(),
            })
            .collect()
    }

    pub fn failures(&self) -> impl Iterator<Item = &NotAMember> {
        self.members.values().filter_map(Member::failure)
    }

    /// The prodrome the chain's writers append to, which keys its member and names its rows'
    /// references.
    pub fn home(&self, name: &ChainName) -> Result<Option<Hash>, NotAMember> {
        Ok(home_of(self.held(name)?.dag))
    }

    /// The chains a reading of the functions of `roots` reads: each root that names a member (by its chain name or
    /// its genesis), and every member a function of one of them refers to with a qualified reference, to a fixpoint.
    /// A qualifier that names no member of the set is `unheld`: the chain may be one not read yet.
    #[must_use]
    pub fn reached<'r>(&self, roots: impl IntoIterator<Item = &'r str>) -> Reached {
        let mut reached = Reached::default();
        let mut queue: Vec<String> = roots.into_iter().map(str::to_owned).collect();
        while let Some(qualifier) = queue.pop() {
            match self.member_named(&qualifier) {
                None => {
                    reached.unheld.insert(qualifier);
                }
                Some(chain) => {
                    if reached.chains.insert(chain.clone()) {
                        queue.extend(self.named_by(&chain));
                    }
                }
            }
        }
        reached
    }

    fn member_named(&self, qualifier: &str) -> Option<ChainName> {
        self.members
            .keys()
            .find(|name| name.as_str() == qualifier)
            .cloned()
            .or_else(|| self.owners.get(&Hash::new(qualifier).ok()?).cloned())
    }

    /// The qualifiers the functions of chain `name` name.
    fn named_by(&self, name: &ChainName) -> Vec<String> {
        let Some(home) = self.home(name).ok().flatten() else {
            return Vec::new();
        };
        let stores = self.stores_of(name);
        let Some(member) = stores.member(&Prodrome::Genesis(home)) else {
            return Vec::new();
        };
        member
            .specs
            .values()
            .flat_map(|spec| stores_named(spec))
            .map(str::to_owned)
            .collect()
    }

    /// The chain's `view::entries`, each priced through the whole set; a failed chain keeps its
    /// own prices.
    pub fn entries(&self, name: &ChainName) -> Result<Vec<Entry>, NotAMember> {
        let held = self.held(name)?;
        let mut rows =
            prodrome_reading::view::entries(&held.sides.0, &held.sides.1, self.at, held.untrusted)
                .map_err(|failed| NotAMember::Unread(name.clone(), failed.to_string()))?;
        let home = home_of(held.dag);
        let now = self.instant();
        let stores = self.stores_of(name);
        let mut links = fpl::Links::new(&stores);
        for row in &mut rows {
            let Some((node, member)) = node_of(&stores, row, home.as_ref()) else {
                continue;
            };
            let linked = links.link(&node);
            row.price = Price::read(row.spec().clone(), linked, &node, &stores, now, &member.env);
        }
        Ok(rows)
    }

    /// The environment the rows of chain `name` are priced against: its home prodrome's bindings,
    /// `None` where it holds no prodrome.
    pub fn env(&self, name: &ChainName) -> Result<Option<fpl::Env>, NotAMember> {
        let Some(home) = home_of(self.held(name)?.dag) else {
            return Ok(None);
        };
        Ok(self
            .stores_of(name)
            .member(&Prodrome::Genesis(home))
            .map(|member| member.env.clone()))
    }

    /// The set as the chain `name`'s rows read it: with its own reading at its genesis, where a
    /// chain held later began with the same one.
    fn stores_of(&self, name: &ChainName) -> std::borrow::Cow<'_, Stores> {
        match (self.displaced.get(name), self.held(name)) {
            (Some((genesis, own)), Ok(held)) => {
                std::borrow::Cow::Owned(held.priced(self.stores.clone(), genesis, own.clone()))
            }
            (None, _) | (_, Err(_)) => std::borrow::Cow::Borrowed(&self.stores),
        }
    }

    /// When `row` next shows a different price; never for an unlinked function, and `None` for
    /// a row of an unread member.
    pub fn next_change(
        &self,
        name: &ChainName,
        row: &Entry,
        observation: Observation,
    ) -> Result<Option<NextChange>, NotAMember> {
        let home = home_of(self.held(name)?.dag);
        Ok(
            node_of(&self.stores_of(name), row, home.as_ref()).map(|(_, member)| {
                observe::linked_next_change(row.linked(), self.instant(), &member.env, observation)
            }),
        )
    }

    /// The first of every row's next change and every later object stamp, since a fold believes
    /// an event from its `at` on (SPEC §1); never late, possibly early.
    pub fn next(
        &self,
        name: &ChainName,
        rows: &[Entry],
        observation: Observation,
    ) -> Result<NextChange, NotAMember> {
        let now = self.instant();
        let stamped = NextChange {
            at: self
                .members
                .values()
                .filter_map(|member| member.held().ok())
                .flat_map(|held| &held.sides.0)
                .filter_map(|node| node.event().map(|event| fpl::instant_of(event.at())))
                .filter(|at| *at > now)
                .min(),
            exact: true,
        };
        let home = home_of(self.held(name)?.dag);
        let stores = self.stores_of(name);
        Ok(rows.iter().fold(stamped, |first, row| {
            let Some((_, member)) = node_of(&stores, row, home.as_ref()) else {
                return first;
            };
            if cannot_improve(first, row.linked(), now, &member.env, observation) {
                return first;
            }
            first.sooner(observe::linked_next_change_before(
                row.linked(),
                now,
                &member.env,
                observation,
                first.at,
            ))
        }))
    }
}

/// Whether `first.sooner(answer)` is `first` for the answer of `linked`, known without asking
/// it. Nothing answers before the microsecond after `now`. A row whose stretch at `now` the exact
/// fragment does not cover, with no knot up to that microsecond, answers a bound, which is never exact, and the bound search is the
/// slow part of a fold; where `first` already stands at that microsecond it can neither move
/// `first.at` nor make it exact.
fn cannot_improve(
    first: NextChange,
    linked: &fpl::Linked,
    now: Instant,
    env: &fpl::Env,
    observation: Observation,
) -> bool {
    let Some(at) = first.at else {
        return false;
    };
    let least = now + chrono::Duration::microseconds(1);
    if at > least {
        return false;
    }
    first.exact
        || (linked
            .schedule()
            .knots()
            .iter()
            .all(|(knot, _)| *knot <= now || *knot > least)
            && matches!(linked.at(now), fpl::Standing::Term(closed)
                if observe::observed(closed, now, env, observation).is_none()))
}

#[cfg(test)]
mod tests {
    use prodrome_fpl::fpl;
    use suzatary_testkit::world::minutes;

    use super::*;

    fn an_answer() -> impl proptest::strategy::Strategy<Value = NextChange> {
        use proptest::prelude::*;
        (proptest::option::of(0i64..20), any::<bool>()).prop_map(|(hours, exact)| NextChange {
            at: hours.map(|h| fpl::instant_of(minutes(0)) + chrono::Duration::hours(h)),
            exact: exact || hours.is_none(),
        })
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(64))]

        /// `NextChange::sooner` is a meet, never-and-exact its identity, answering the earliest instant.
        #[test]
        fn sooner_is_a_meet(a in an_answer(), b in an_answer(), c in an_answer()) {
            let never = NextChange { at: None, exact: true };
            proptest::prop_assert_eq!(a.sooner(b.sooner(c)), a.sooner(b).sooner(c));
            proptest::prop_assert_eq!(a.sooner(b), b.sooner(a));
            proptest::prop_assert_eq!(a.sooner(a), a);
            proptest::prop_assert_eq!(a.sooner(never), a);
            let first = [a.at, b.at].into_iter().flatten().min();
            proptest::prop_assert_eq!(a.sooner(b).at, first);
        }
    }
}

/// What [`ChainSet::reached`] found.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Reached {
    pub chains: BTreeSet<ChainName>,
    pub unheld: BTreeSet<String>,
}
