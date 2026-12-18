//! The todo chains as one set of prodromes (design §6.3.1, SPEC law 41), each member keyed by its
//! writers' genesis and read under its own policy. Every price goes through this one set, so a
//! row and the proposal that serves it are one number.
//!
//! A chain that does not read is held as that failure: a reference into it reads `∅`, and no
//! other member's price moves.
//!
//! The Prodrome's `fold::stores` takes one policy and leaves out the legacy prodrome, so each
//! member is keyed here as `nest::Set` keys it, by `Dag::geneses`.

mod nexts;
mod read;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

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

use nexts::{Fact, Kept, Nexts};
pub use read::Read;

/// A member's reading at one instant; `None` for a chain nothing has begun.
pub type Reading = Result<Option<(Hash, fpl::Member)>, NotAMember>;

/// One chain's last memo, kept with the last event instant it saw; hold it beside exactly the objects it read.
#[derive(Debug, Default)]
pub struct Remembered(Mutex<Option<(Option<Datetime>, Memo)>>);

/// What a chain's events up to one instant fix, each made once however many requests ask: the
/// member's reading, the chain's rows and the words its todos hold. A row reads only its price
/// from the instant asked, so a set prices the kept rows again. Its `nexts` are the rows' next
/// changes, which also read the other chains' readings.
#[derive(Debug, Clone)]
pub struct Memo {
    /// Names this reading among all the memos made, so a set of readings can be told from another.
    id: u64,
    reading: Reading,
    rows: Arc<OnceLock<Result<Vec<Entry>, NotAMember>>>,
    noted: Arc<OnceLock<Noted>>,
    nexts: Arc<Nexts>,
}

/// The entries each todo of a chain holds itself, as [`suzatary_record::context::own`] reads them.
pub type Noted = BTreeMap<String, Vec<Reaching>>;

impl Memo {
    fn of(reading: Reading) -> Memo {
        static MADE: AtomicU64 = AtomicU64::new(0);
        Memo {
            id: MADE.fetch_add(1, Ordering::Relaxed),
            reading,
            rows: Arc::default(),
            noted: Arc::default(),
            nexts: Arc::default(),
        }
    }
}

impl Remembered {
    /// A fold reads the events dated at or before its instant and nothing else of the instant, so
    /// what it reads is the same at every instant from one event to the next: a request at the time
    /// now finds the memo the last one made.
    pub fn memo(&self, held: Held<'_>, at: Datetime) -> Memo {
        let seen = held
            .sides
            .0
            .iter()
            .filter_map(|node| node.event().map(prodrome_todo::event::TodoEvent::at))
            .filter(|when| *when <= at)
            .max();
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((last, memo)) = kept.as_ref()
            && *last == seen
        {
            return memo.clone();
        }
        let memo = Memo::of(reading(held, at));
        *kept = Some((seen, memo.clone()));
        memo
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
use suzatary_record::context::{self, Reaching};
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
    Priced(Held<'a>, Memo),
    Failed(Held<'a>, NotAMember),
    Unread(NotAMember),
}

impl<'a> Member<'a> {
    fn held(&self) -> Result<&Held<'a>, &NotAMember> {
        match self {
            Member::Priced(held, _) | Member::Failed(held, _) => Ok(held),
            Member::Unread(why) => Err(why),
        }
    }

    fn failure(&self) -> Option<&NotAMember> {
        match self {
            Member::Priced(..) => None,
            Member::Failed(_, why) | Member::Unread(why) => Some(why),
        }
    }

    /// The memo of a member that holds a reading: the stores of the set are made of these, and
    /// every other member keeps the prices it was read at.
    fn read_memo(&self) -> Option<&Memo> {
        match self {
            Member::Priced(_, memo) if matches!(memo.reading, Ok(Some(_))) => Some(memo),
            Member::Priced(..) | Member::Failed(..) | Member::Unread(_) => None,
        }
    }

    /// What `make` reads of the chain, made once for a priced member however many requests ask. A
    /// failed member keeps the prices of the instant asked, so it reads each time.
    fn kept<T: Clone>(&self, cell: fn(&Memo) -> &OnceLock<T>, make: impl FnOnce() -> T) -> T {
        match self {
            Member::Priced(_, memo) => cell(memo).get_or_init(make).clone(),
            Member::Failed(..) | Member::Unread(_) => make(),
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
        let memo = Memo::of(reading(held, self.at));
        self.hold_as(held, memo)
    }

    #[must_use]
    pub fn hold_remembered(self, held: Held<'a>, remembered: &Remembered) -> ChainSet<'a> {
        let memo = remembered.memo(held, self.at);
        self.hold_as(held, memo)
    }

    fn hold_as(mut self, held: Held<'a>, memo: Memo) -> ChainSet<'a> {
        let member = match memo.reading.clone() {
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
                Member::Priced(held, memo)
            }
            // No member prices these rows, so each keeps the price it was read at: they are read
            // each time, from a memo no request shares.
            Ok(None) => Member::Priced(held, Memo::of(Ok(None))),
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
        self.member(name)?.held().map_err(Clone::clone)
    }

    fn member(&self, name: &ChainName) -> Result<&Member<'a>, NotAMember> {
        self.members
            .get(name)
            .ok_or_else(|| NotAMember::Absent(name.clone()))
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

    /// The chain's `view::entries`, each priced through the whole set; a failed chain keeps its
    /// own prices.
    pub fn entries(&self, name: &ChainName) -> Result<Vec<Entry>, NotAMember> {
        let held = self.held(name)?;
        let mut rows = self.member(name)?.kept(
            |memo| &memo.rows,
            || {
                prodrome_reading::view::entries(
                    &held.sides.0,
                    &held.sides.1,
                    self.at,
                    held.untrusted,
                )
                .map_err(|failed| NotAMember::Unread(name.clone(), failed.to_string()))
            },
        )?;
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

    /// The entries each todo of chain `name` holds itself, for the todos that hold any.
    pub fn noted(&self, name: &ChainName) -> Result<Noted, NotAMember> {
        let held = self.held(name)?;
        Ok(self.member(name)?.kept(
            |memo| &memo.noted,
            || context::own(held.sides, held.untrusted, self.at),
        ))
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
        let scratch = Nexts::default();
        let nexts = self
            .member(name)?
            .read_memo()
            .map_or(&scratch, |memo| &*memo.nexts);
        let witness: Vec<u64> = self
            .members
            .values()
            .filter_map(|member| Some(member.read_memo()?.id))
            .collect();
        let mut kept = nexts.lock(&witness);
        Ok(rows.iter().fold(stamped, |first, row| {
            let Some((_, member)) = node_of(&stores, row, home.as_ref()) else {
                return first;
            };
            meet_row(first, row, now, &member.env, observation, &mut kept)
        }))
    }
}

/// The first of `first` and the next change of `row`, asking the row only where `first` does not
/// already settle it and no fact kept for it holds.
fn meet_row(
    first: NextChange,
    row: &Entry,
    now: Instant,
    env: &fpl::Env,
    observation: Observation,
    kept: &mut Kept,
) -> NextChange {
    let key = row.key.as_str();
    let linked = row.linked();
    let held = kept.holding(key, now);
    if let Some(Fact::Moves(answer)) = held {
        return first.sooner(answer);
    }
    let loose = || {
        matches!(held, Some(Fact::Loose)) || {
            let loose = matches!(linked.at(now), fpl::Standing::Term(closed)
                if observe::observed(closed, now, env, observation).is_none());
            if loose {
                kept.keep(key, now, linked.stretch(now).1, Fact::Loose);
            }
            loose
        }
    };
    if cannot_improve(first, linked, now, loose) {
        return first;
    }
    let answer = observe::linked_next_change_before(linked, now, env, observation, first.at);
    kept.keep(key, now, answer.at, Fact::Moves(answer));
    first.sooner(answer)
}

/// Whether `first.sooner(answer)` is `first` for the answer of `linked`, known without asking
/// it. Nothing answers before the microsecond after `now`. A row whose stretch at `now` the exact
/// fragment does not cover (`loose`), with no knot up to that microsecond, answers a bound, which
/// is never exact, and the bound search is the slow part of a fold; where `first` already stands
/// at that microsecond it can neither move `first.at` nor make it exact.
fn cannot_improve(
    first: NextChange,
    linked: &fpl::Linked,
    now: Instant,
    loose: impl FnOnce() -> bool,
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
            && loose())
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
