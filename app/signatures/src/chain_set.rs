//! The todo chains as one set of prodromes (design §6.3.1, SPEC law 41), each member keyed by its
//! writers' genesis and read under its own policy. Every price goes through this one set, so a
//! row and the proposal that serves it are one number.
//!
//! A chain that does not read is held as that failure: a reference into it reads `∅`, and no
//! other member's price moves.

mod read;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use prodrome_dag::dag::Dag;
use prodrome_dag::registers;
use prodrome_data::event::Hash;
use prodrome_data::instant::Instant;
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_fpl::breaks::{Knot, linked_series_knots};
use prodrome_fpl::fpl::{self, FplError, Prodrome, Stores};
use prodrome_fpl::observe::{self, NextChange, Observation};
use prodrome_reading::fold;
use prodrome_reading::groups::{Accounted, Located, Moves, Plan, Shape, located};
use prodrome_reading::view::{Price, Unlinked};
use prodrome_term::term::{Term, TermF};
use prodrome_todo::event::Effects;

pub use read::Read;

/// A member's reading at one instant; `None` for a chain nothing has begun.
pub type Reading = Result<Option<(Hash, fpl::Member)>, NotAMember>;

/// What a chain's events up to one instant fix: the member's reading, the rows and the words its
/// todos hold. A row reads its price from the instant asked, so a set prices the kept rows again.
#[derive(Debug, Clone)]
pub struct Memo {
    reading: Reading,
    rows: Arc<OnceLock<Result<Vec<Entry>, NotAMember>>>,
    noted: Arc<OnceLock<Noted>>,
}

/// The entries each todo of a chain holds itself, as [`suzatary_record::context::own`] reads them.
pub type Noted = BTreeMap<String, Vec<Reaching>>;

impl Memo {
    fn of(reading: Reading) -> Memo {
        Memo {
            reading,
            rows: Arc::default(),
            noted: Arc::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Content {
    pub name: ChainName,
    pub untrusted: Untrusted,
    pub dag: Dag<ChainEvent>,
    pub sides: Sides,
}

/// What the rows of one chain read: the home their references are named from, and their levels by
/// the plan. A goal's own term does not say what the work finished since its judgment did for it,
/// so a reader asks for a value here and not of the row.
#[derive(Debug, Clone, Default)]
pub struct Levels {
    pub home: Option<Hash>,
    planned: BTreeMap<Located, f64>,
}

impl Levels {
    /// The levels of `rows` at `now`, whose functions read `stores`.
    ///
    /// The plan gives a level to each open row, except to a group with a member that is not one of
    /// `rows`: the plan reads such a member as `∅`, also where a store of `stores` holds it.
    pub fn of(rows: &[Entry], stores: &Stores, now: Instant) -> Result<Levels, FplError> {
        let plan = Plan::read_unpriced(rows, now, &Moves::of(rows), stores)?;
        let held: BTreeSet<Located> = rows.iter().map(located).collect();
        let planned = rows
            .iter()
            .filter(|row| row.is_open())
            .map(located)
            .filter(|at| plan.shape(at).is_none_or(|shape| within(&shape, &held)))
            .filter_map(|at| plan.level(&at).map(|level| (at, level)))
            .collect();
        Ok(Levels {
            home: None,
            planned,
        })
    }

    /// Whether the number of `row` is the plan's level and not its own term's reading.
    fn plans(&self, row: &Entry) -> bool {
        row.unlinked().is_none() && self.planned.contains_key(&located(row))
    }

    /// The level of `row`, which is one of the rows these levels were read from: the plan's, or
    /// the row's own value where the plan gives none.
    pub fn value<'e>(&self, row: &'e Entry) -> Result<Option<f64>, Unlinked<'e>> {
        let own = row.value()?;
        Ok(own.map(|own| self.planned.get(&located(row)).copied().unwrap_or(own)))
    }
}

/// Whether each member of the tree `shape` is one of `held`.
fn within(shape: &Shape, held: &BTreeSet<Located>) -> bool {
    match shape {
        Shape::Leaf(at) | Shape::Loop(at) => held.contains(at),
        Shape::Lacking(_) => false,
        Shape::Group { members, .. } => members.iter().all(|member| within(member, held)),
    }
}

/// A chain's content and its readings, one per stretch between two event dates. A write makes a
/// new `Readings`. The removed form does not compile:
///
/// ```compile_fail
/// use suzatary_signatures::chain_set::{ChainSet, Held, Readings};
/// fn removed<'a>(set: ChainSet<'a>, held: Held<'a>, kept: &Readings) -> ChainSet<'a> {
///     set.hold_remembered(held, kept)
/// }
/// ```
#[derive(Debug)]
pub struct Readings {
    content: Arc<Content>,
    stretches: OnceLock<Stretches>,
}

/// The distinct event dates, ascending, and a slot for each stretch they cut.
#[derive(Debug)]
struct Stretches {
    knots: Vec<Datetime>,
    memos: Box<[OnceLock<Memo>]>,
}

impl Readings {
    #[must_use]
    pub fn of(content: Arc<Content>) -> Readings {
        Readings {
            content,
            stretches: OnceLock::new(),
        }
    }

    #[must_use]
    pub fn held(&self) -> Held<'_> {
        Held {
            name: &self.content.name,
            dag: &self.content.dag,
            sides: &self.content.sides,
            untrusted: &self.content.untrusted,
        }
    }

    /// What the rows at `at`, or at the latest event for none, qualify their references with. A
    /// chain whose rows do not read names nothing, since nothing prices it.
    fn qualifiers(&self, at: Option<Datetime>) -> BTreeSet<String> {
        let latest = || {
            let nodes = self.content.sides.0.iter();
            nodes
                .filter_map(|node| node.event().map(|event| event.header.at))
                .max()
        };
        let Some(at) = at.or_else(latest) else {
            return BTreeSet::new();
        };
        let (memo, _) = self.stretch(at);
        let Ok(rows) = memo.rows.get_or_init(|| rows_of(self.held(), at)) else {
            return BTreeSet::new();
        };
        rows.iter().flat_map(|row| qualifiers(row.spec())).collect()
    }

    /// The memo of the stretch `at` lies in, and the date that ends it.
    pub fn stretch(&self, at: Datetime) -> (&Memo, Option<Datetime>) {
        let stretches = self.stretches.get_or_init(|| {
            let knots: Vec<Datetime> = self
                .content
                .sides
                .0
                .iter()
                .filter_map(|node| node.event().map(|event| event.header.at))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            let memos = (0..=knots.len()).map(|_| OnceLock::new()).collect();
            Stretches { knots, memos }
        });
        let index = stretches.knots.partition_point(|knot| *knot <= at);
        let memo = stretches.memos[index].get_or_init(|| Memo::of(reading(self.held(), at)));
        (memo, stretches.knots.get(index).copied())
    }
}

/// `held`'s rows at `at`, each at the price its own chain gives it.
fn rows_of(held: Held<'_>, at: Datetime) -> Result<Vec<Entry>, NotAMember> {
    prodrome_reading::view::entries(&held.sides.0, &held.sides.1, at, held.untrusted)
        .map_err(|failed| NotAMember::Unread(held.name.clone(), failed.to_string()))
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
    Priced(Held<'a>, Memo, Option<Datetime>),
    Failed(Held<'a>, NotAMember, Option<Datetime>),
    Unread(NotAMember),
}

impl<'a> Member<'a> {
    fn held(&self) -> Result<&Held<'a>, &NotAMember> {
        match self {
            Member::Priced(held, ..) | Member::Failed(held, ..) => Ok(held),
            Member::Unread(why) => Err(why),
        }
    }

    /// The date that ends the stretch this member was read in.
    fn end(&self) -> Option<Datetime> {
        match self {
            Member::Priced(.., end) | Member::Failed(_, _, end) => *end,
            Member::Unread(_) => None,
        }
    }

    fn failure(&self) -> Option<&NotAMember> {
        match self {
            Member::Priced(..) => None,
            Member::Failed(_, why, _) | Member::Unread(why) => Some(why),
        }
    }

    /// What `make` reads of the chain; a failed member keeps the prices of the instant asked.
    fn kept<T: Clone>(&self, cell: fn(&Memo) -> &OnceLock<T>, make: impl FnOnce() -> T) -> T {
        match self {
            Member::Priced(_, memo, _) => cell(memo).get_or_init(make).clone(),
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

fn qualifiers(term: &Term) -> BTreeSet<String> {
    term.cata(|layer: TermF<BTreeSet<String>>| {
        let mut named: BTreeSet<String> = layer.children().into_iter().flatten().cloned().collect();
        if let TermF::Ref {
            store: Some(store), ..
        } = &layer
        {
            named.insert(store.clone());
        }
        named
    })
}

/// The chains of `known` that a reading of `chain` at `at` reads: itself, and every chain that its
/// rows, or theirs, qualify a reference with. A chain not in `held` says nothing of its own rows
/// until it is. A name that no chain has reads `∅` whatever is held. A genesis that no chain of
/// `held` begins with may be one of those not held, so it names all of them.
#[must_use]
pub fn reads(
    chain: &ChainName,
    at: Option<Datetime>,
    known: &BTreeSet<ChainName>,
    held: &[&Readings],
) -> BTreeSet<ChainName> {
    let mut reads = BTreeSet::new();
    let mut next = vec![chain.clone()];
    while let Some(name) = next.pop() {
        let readings = held.iter().find(|r| *r.held().name == name);
        if reads.insert(name) {
            for qualifier in readings.into_iter().flat_map(|r| r.qualifiers(at)) {
                if let Ok(named) = ChainName::new(qualifier.as_str()) {
                    next.extend(known.get(&named).cloned());
                    continue;
                }
                let begun: Vec<ChainName> = held
                    .iter()
                    .map(|r| r.held())
                    .filter(|h| home_of(h.dag).is_some_and(|g| g.to_hex() == qualifier))
                    .map(|h| h.name.clone())
                    .collect();
                if begun.is_empty() {
                    next.extend(known.iter().cloned());
                } else {
                    next.extend(begun);
                }
            }
        }
    }
    reads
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
    pub fn read(chains: impl IntoIterator<Item = &'a Readings>, at: Datetime) -> ChainSet<'a> {
        chains.into_iter().fold(ChainSet::new(at), ChainSet::hold)
    }

    /// Never refused: a chain whose reading fails is held as that failure.
    #[must_use]
    pub fn hold(self, readings: &'a Readings) -> ChainSet<'a> {
        let (memo, end) = readings.stretch(self.at);
        self.hold_as(readings.held(), memo.clone(), end)
    }

    fn hold_as(mut self, held: Held<'a>, memo: Memo, end: Option<Datetime>) -> ChainSet<'a> {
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
                Member::Priced(held, memo, end)
            }
            // No member prices these rows, so each keeps the price it was read at: they are read
            // each time, from a memo no request shares.
            Ok(None) => Member::Priced(held, Memo::of(Ok(None)), end),
            Err(failure) => Member::Failed(held, failure, end),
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

    /// The prodrome the chain's writers append to.
    pub fn home(&self, name: &ChainName) -> Result<Option<Hash>, NotAMember> {
        Ok(home_of(self.held(name)?.dag))
    }

    /// The chain's `view::entries`, each priced through the whole set.
    pub fn entries(&self, name: &ChainName) -> Result<Vec<Entry>, NotAMember> {
        let held = self.held(name)?;
        let mut rows = self
            .member(name)?
            .kept(|memo| &memo.rows, || rows_of(*held, self.at))?;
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

    /// The levels of `rows`, which are the chain `name`'s.
    pub fn levels(&self, name: &ChainName, rows: &[Entry]) -> Result<Levels, NotAMember> {
        let home = self.home(name)?;
        if rows.is_empty() {
            return Ok(Levels {
                home,
                ..Levels::default()
            });
        }
        let stores = self.stores_of_rows(name, rows)?;
        let levels = Levels::of(rows, &stores, self.instant())
            .map_err(|failed| NotAMember::Unread(name.clone(), failed.to_string()))?;
        Ok(Levels { home, ..levels })
    }

    /// How the plan came to [`Levels::value`] of `row`, one of the chain `name`'s `rows`, whose
    /// `levels` these are. `None` where the plan does not level the row.
    pub fn account(
        &self,
        name: &ChainName,
        rows: &[Entry],
        levels: &Levels,
        row: &Entry,
    ) -> Result<Option<Accounted<Located>>, NotAMember> {
        if !levels.plans(row) {
            return Ok(None);
        }
        let stores = self.stores_of_rows(name, rows)?;
        Plan::account_with(
            rows,
            &located(row),
            self.instant(),
            &Moves::of(rows),
            &stores,
        )
        .map_err(|failed| NotAMember::Unread(name.clone(), failed.to_string()))
    }

    /// The level of `row`, one of the chain `name`'s `rows`, over `[from, to]`, where the todos
    /// `done` are done at the set's instant. With none it is the function that [`Levels::value`]
    /// reads there, so the knot there is that value. `past` gives the chain's bindings as they were
    /// believed at an instant.
    pub fn level_series(
        &self,
        name: &ChainName,
        rows: &[Entry],
        (row, done): (&Entry, &BTreeSet<Located>),
        (from, to): (Instant, Instant),
        past: impl Fn(Instant) -> fpl::Env,
    ) -> Result<Vec<Knot>, NotAMember> {
        let levels = self.levels(name, rows)?;
        let stores = self.stores_of_rows(name, rows)?;
        let now = self.instant();
        let at = located(row);
        let planned = levels.plans(row);
        let series = |from, to| {
            if !planned {
                return Ok(linked_series_knots(row.linked(), from, to, &past));
            }
            // Every situation and action of a plan is a row's, so it asks for this chain's past
            // alone.
            Plan::level_series_with(
                rows,
                (&at, done),
                (from, to),
                now,
                &Moves::of(rows),
                &stores,
                |_, t| past(t),
            )
            .map_err(|failed| NotAMember::Unread(name.clone(), failed.to_string()))
        };
        // Read in two parts, so that a knot stands at now.
        let mut knots = series(from, now)?.knots;
        knots.retain(|knot| knot.at < now);
        knots.extend(series(now, to)?.knots);
        Ok(knots)
    }

    /// The set's stores with the member of `rows`, which are the chain `name`'s, under the key
    /// their genesis gives them.
    pub fn stores_of_rows(
        &self,
        name: &ChainName,
        rows: &[Entry],
    ) -> Result<std::borrow::Cow<'_, Stores>, NotAMember> {
        let home = self.home(name)?;
        let stores = self.stores_of(name);
        let member = rows.first().and_then(|row| {
            let (prodrome, _) = located(row);
            let (_, member) = node_of(&stores, row, home.as_ref())?;
            Some((prodrome, member.clone()))
        });
        Ok(match member {
            Some((prodrome, member)) => {
                std::borrow::Cow::Owned(Stores::clone(&stores).with(prodrome, member))
            }
            None => stores,
        })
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

    /// The first of every row's next change, every later deadline of an open todo, which lowers
    /// the goals it is missed for, and every later object stamp, since a fold believes an event
    /// from its `at` on (SPEC §1).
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
                .filter_map(Member::end)
                .map(fpl::instant_of)
                .chain(deadlines(rows).filter(|deadline| *deadline > now))
                .min(),
            exact: true,
        };
        let home = home_of(self.held(name)?.dag);
        let stores = self.stores_of(name);
        Ok(rows.iter().fold(stamped, |first, row| {
            let Some((_, member)) = node_of(&stores, row, home.as_ref()) else {
                return first;
            };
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

fn deadlines(rows: &[Entry]) -> impl Iterator<Item = Instant> {
    rows.iter()
        .filter(|row| row.is_open())
        .flat_map(|row| &row.reading.effects)
        .filter_map(|effects| match effects {
            Effects::Due { deadline, .. } => Some(fpl::instant_of(*deadline)),
            Effects::Open { .. } => None,
        })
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
