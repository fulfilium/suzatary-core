//! The one list: every open task of every store the set holds, each row with its store and its
//! package, ordered by its reading under the waits ([`crate::waits`]), most urgent first. One
//! store's list is this list restricted to that store's rows.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use prodrome_dag::dag::Dag;
use prodrome_dag::policy::Policy;
use prodrome_dag::{fold, registers};
use prodrome_data::event::{Hash, TodoId};
use prodrome_data::policy::Standing;
use prodrome_data::schema::Schema;
use prodrome_fpl::fpl;
use prodrome_fpl::plan::Plan;
use prodrome_reading::groups::Groups;
use prodrome_todo::payload::Payload;
use serde::Serialize;
use suzatary_base::chains::ChainName;
use suzatary_base::escape::string_text;
use suzatary_base::reference::{GenesisPrefix, GlobalTodo, Reference, TodoRef, mentions};
use suzatary_record::decoration::records_of;
use suzatary_record::record::{Authored, ChainEvent, Entry, Envelope};
use suzatary_signatures::chain_set::{ChainSet, NotAMember, home};

use crate::objectives::{self, Price, Priced};
use crate::wait::{self, Held, Kept, Missing, Wait};
use crate::waits::{self, Reading};
use suzatary_record::group::Group;
use suzatary_record::role::Role;
use suzatary_todo::shown::{OpenRow, open, open_row, percent};
use suzatary_todo::view::recalibrated;

/// One open task of the one list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListRow {
    /// The store it lives in, by the name this deployment gives it.
    pub chain: ChainName,
    /// Its name in every store and on every deployment, its prodrome's whole genesis.
    #[serde(serialize_with = "spelled")]
    pub name: GlobalTodo,
    #[serde(flatten)]
    pub row: OpenRow,
    pub reading: Urgency,
    pub composition: Composition,
    pub calibration: Calibration,
}

/// The rows of `rows` that are no group, in their order.
pub fn todos(rows: &[ListRow]) -> impl Iterator<Item = &ListRow> {
    rows.iter()
        .filter(|row| !matches!(row.composition, Composition::Group { .. }))
}

/// What a todo's term makes of it: a leaf, a situation, or a group of members.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type")]
pub enum Composition {
    Leaf,
    /// A fact with a level, which no price reads.
    Situation,
    /// A mean over `members`, in the words of its rule's first line.
    Group {
        rule: String,
        members: Vec<String>,
    },
}

/// Whether a group's calibration, or a member's weight or offset in one, changed within the last day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type")]
pub enum Calibration {
    Steady,
    /// The latest change, an ISO 8601 instant.
    Changed {
        at: String,
    },
}

/// A row's reading, as the list prints it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type")]
pub enum Urgency {
    /// Its own fulfillment orders it.
    Own,
    /// Its price under its store's objectives orders it, every objective it is under named, in
    /// id order.
    Priced {
        percent: String,
        groups: Vec<String>,
    },
    /// Its one-shot deadline has passed, so no plan can do it and no price orders it. It stands
    /// below the numbered rows, with its reading at the deadline (`None` where that reads `∅`).
    Missed {
        at_deadline: Option<String>,
        groups: Vec<String>,
    },
    /// A task that waits on it is more urgent, and its price orders this row.
    Raised { percent: String, by: TodoRef },
    /// A situation has no price: this is its level now (`None` where its term reads `∅`), and it
    /// stands below the numbered rows.
    Level { level: Option<String> },
}

/// How the list reads one store.
#[derive(Debug, Clone, Copy)]
pub struct Store<'a> {
    pub chain: &'a ChainName,
    pub kept: Kept,
}

/// A wait the list could not follow: a task's reference to a todo that moves nothing here.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Unresolved {
    pub waiter: TodoRef,
    pub reference: Reference,
    pub missing: Missing,
}

/// The one list, every store that did not read and why, and every wait it could not follow.
#[derive(Debug, Clone)]
pub struct Listed {
    pub rows: Vec<ListRow>,
    pub failed: Vec<NotAMember>,
    pub unresolved: Vec<Unresolved>,
}

/// The one list of `stores`, in their order, read through `set`. A store absent from the set
/// reads as no rows, and a wait into it moves nothing and is said in `unresolved`.
#[must_use]
pub fn listed(set: &ChainSet<'_>, stores: &[Store<'_>]) -> Listed {
    let now = set.instant();
    let mut failed = Vec::new();
    let mut read_stores = Vec::new();
    let mut holding = Held::default();
    for (place, store) in stores.iter().enumerate() {
        let read = set.held(store.chain).and_then(|chain| {
            let entries = set.entries(store.chain)?;
            let calibrated = recalibrated(&entries, &objects(chain.dag), now);
            Ok((
                records_of(&chain.sides.0),
                entries,
                registers::fold(&chain.sides.0),
                chain.untrusted,
                // A store of several geneses does not read, so `entries` refused it already.
                home(chain.dag).unwrap_or(None),
                set.env(store.chain)?,
                calibrated,
            ))
        });
        match read {
            Ok((records, entries, folded, untrusted, home, env, calibrated)) => {
                if let Some(home) = &home {
                    holding = holding.with(store.chain.clone(), *home, store.kept);
                }
                read_stores.push((
                    place, store, records, entries, folded, untrusted, home, env, calibrated,
                ));
            }
            Err(why) => failed.push(why),
        }
    }
    let open_tasks: Vec<OpenTask<'_>> = read_stores
        .iter()
        .flat_map(
            |(place, store, records, entries, folded, untrusted, home, _, calibrated)| {
                open(entries, records)
                    .into_iter()
                    .filter_map(move |(entry, record)| {
                        // A row is a record's, so its store holds a prodrome: a genesis or a root.
                        let prodrome = entry.genesis.or(*home)?;
                        let confirmed = folded
                            .prodromes()
                            .get(&entry.genesis)
                            .and_then(|prodrome| prodrome.get(&entry.key))
                            .map(|stream| {
                                fold::read(stream, Some(now), &Believing(*untrusted)).records()
                            })
                            .unwrap_or_default();
                        Some(OpenTask {
                            place: *place,
                            store,
                            prodrome,
                            entry,
                            record,
                            role: record.payload.role(),
                            confirmed,
                            calibration: calibrated
                                .get(entry.key.as_str())
                                .map_or(Calibration::Steady, |at| Calibration::Changed {
                                    at: fpl::iso(*at),
                                }),
                        })
                    })
            },
        )
        .collect();
    let refs: Vec<TodoRef> = open_tasks
        .iter()
        .map(|open| TodoRef {
            chain: open.store.chain.clone(),
            id: open.entry.key.clone(),
        })
        .collect();
    let prices: BTreeMap<usize, BTreeMap<TodoId, Priced>> = read_stores
        .iter()
        .filter_map(|(place, _, _, _, _, _, _, env, _)| {
            let open: Vec<(&Entry, &Authored)> = open_tasks
                .iter()
                .filter(|open| open.place == *place)
                .map(|open| (open.entry, open.record))
                .collect();
            Some((
                *place,
                objectives::prices(&open, env.as_ref()?, now, &Plan::new()),
            ))
        })
        .collect();
    let bases = bases(&open_tasks, &prices);
    let own: Vec<Option<f64>> = bases.iter().map(Basis::value).collect();
    let (edges, unresolved) = followed(&open_tasks, &refs, &holding);
    let readings = waits::readings(&own, &edges);
    Listed {
        rows: ordered(open_tasks, &bases, readings, &refs),
        failed,
        unresolved,
    }
}

/// What a task's own reading is: its fulfillment, or its price under its store's objectives.
#[derive(Debug, Clone, Copy)]
enum Basis<'a> {
    Own(Option<f64>),
    /// A situation's level now: no price, so it orders no row.
    Level(Option<f64>),
    Priced {
        price: Price,
        groups: &'a BTreeSet<TodoId>,
    },
}

impl Basis<'_> {
    fn value(&self) -> Option<f64> {
        match self {
            Basis::Own(value) => *value,
            Basis::Priced {
                price: Price::Open(price),
                ..
            } => Some(*price),
            Basis::Level(_)
            | Basis::Priced {
                price: Price::Missed(_),
                ..
            } => None,
        }
    }
}

/// Each open task's row, ordered by its reading, most urgent first.
fn ordered(
    open_tasks: Vec<OpenTask<'_>>,
    bases: &[Basis<'_>],
    readings: Vec<Reading>,
    refs: &[TodoRef],
) -> Vec<ListRow> {
    let groups = groups_by_store(&open_tasks);
    let mut rows: Vec<(Option<f64>, usize, &Entry, ListRow)> = open_tasks
        .into_iter()
        .zip(bases)
        .zip(readings)
        .map(|((open, basis), reading)| {
            let OpenTask {
                place,
                store,
                prodrome,
                entry,
                record,
                role,
                calibration,
                ..
            } = open;
            let row = open_row(entry, record, &groups[&place]);
            (
                reading.value(basis.value()),
                place,
                entry,
                ListRow {
                    chain: store.chain.clone(),
                    name: GlobalTodo {
                        genesis: GenesisPrefix::whole(&prodrome),
                        id: entry.key.clone(),
                    },
                    row,
                    reading: urgency(reading, *basis, refs),
                    composition: composition(role, record),
                    calibration,
                },
            )
        })
        .collect();
    // Restricted to one store whose readings are all its own, this order is `view::list_order`.
    rows.sort_by(|(x, a, left, _), (y, b, right, _)| {
        match (x, y) {
            (Some(x), Some(y)) => x.total_cmp(y),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        }
        .then_with(|| a.cmp(b))
        .then_with(|| (&left.genesis, &left.key).cmp(&(&right.genesis, &right.key)))
    });
    rows.into_iter().map(|(.., row)| row).collect()
}

/// The groups of each store, by its place in the list.
fn groups_by_store(open_tasks: &[OpenTask<'_>]) -> BTreeMap<usize, Groups> {
    let mut stores: BTreeMap<usize, Vec<(&Entry, &Authored)>> = BTreeMap::new();
    for task in open_tasks {
        stores
            .entry(task.place)
            .or_default()
            .push((task.entry, task.record));
    }
    stores
        .into_iter()
        .map(|(place, open)| {
            let terms = open
                .iter()
                .filter_map(|(entry, record)| Some((entry.key.clone(), record.payload.spec()?)));
            (place, Groups::of(terms))
        })
        .collect()
}

/// One open task of a store that read, with the records its store's policy confirms.
struct OpenTask<'a> {
    place: usize,
    store: &'a Store<'a>,
    /// Its prodrome: its own genesis, or its store's least root where it is a legacy one.
    prodrome: Hash,
    entry: &'a Entry,
    record: &'a Authored,
    role: Role,
    confirmed: Vec<&'a Authored>,
    calibration: Calibration,
}

/// The waits among `open`, as `(waiter, blocker)` indices, and every one that moves nothing.
/// A wait is read from each record the store's policy confirms, whatever is claimed over it,
/// and from every candidate of a conflict between them: a claim's `waiting_on` is shown on its
/// row and moves no other. A wait on a task held and not open moves nothing either.
fn followed(
    open: &[OpenTask<'_>],
    refs: &[TodoRef],
    holding: &Held,
) -> (Vec<(usize, usize)>, Vec<Unresolved>) {
    let index: BTreeMap<&TodoRef, usize> = refs.iter().enumerate().map(|(i, r)| (r, i)).collect();
    let mut edges = Vec::new();
    let mut unresolved = Vec::new();
    for (waiter, task) in open.iter().enumerate() {
        for mention in task
            .confirmed
            .iter()
            .flat_map(|record| mentions(&string_text(record.payload.waiting_on.as_str())))
        {
            match wait::blocker(task.store.kept.audience(), &mention, holding) {
                Wait::On(blocker) => edges.extend(index.get(&blocker).map(|b| (waiter, *b))),
                Wait::Label => {}
                Wait::Missing(missing) => unresolved.push(Unresolved {
                    waiter: refs[waiter].clone(),
                    reference: mention,
                    missing,
                }),
            }
        }
    }
    unresolved.sort();
    unresolved.dedup();
    (edges, unresolved)
}

fn spelled<S: serde::Serializer>(name: &GlobalTodo, to: S) -> Result<S::Ok, S::Error> {
    to.collect_str(name)
}

fn composition(role: Role, record: &Authored) -> Composition {
    match role {
        Role::Situation => Composition::Situation,
        Role::Action => Composition::Leaf,
        Role::Component => {
            Group::of(&record.payload.spec).map_or(Composition::Leaf, |group| Composition::Group {
                rule: group.line(),
                members: group
                    .members
                    .iter()
                    .map(|member| member.id.to_owned())
                    .collect(),
            })
        }
    }
}

fn urgency(reading: Reading, basis: Basis<'_>, refs: &[TodoRef]) -> Urgency {
    match (reading, basis) {
        (_, Basis::Level(level)) => Urgency::Level {
            level: level.map(percent),
        },
        (Reading::Own, Basis::Own(_)) => Urgency::Own,
        (
            Reading::Own,
            Basis::Priced {
                price: Price::Open(price),
                groups,
            },
        ) => Urgency::Priced {
            percent: percent(price),
            groups: names(groups),
        },
        (
            Reading::Own,
            Basis::Priced {
                price: Price::Missed(reading),
                groups,
            },
        ) => Urgency::Missed {
            at_deadline: reading.map(percent),
            groups: names(groups),
        },
        (Reading::Raised { value, by }, _) => Urgency::Raised {
            percent: percent(value),
            by: refs[by].clone(),
        },
    }
}

fn names(groups: &BTreeSet<TodoId>) -> Vec<String> {
    groups
        .iter()
        .map(|group| group.as_str().to_owned())
        .collect()
}

/// A store's policy with every write it does not confirm a claim, content records included:
/// what the store confirms, and so the only writes a wait is read from.
struct Believing<'a, P>(&'a P);

impl<E: Schema, P: Policy<E>> Policy<E> for Believing<'_, P> {
    fn standing(&self, object: &Hash, event: &E) -> Standing {
        if self.0.confirms(object, event) {
            Standing::Binds
        } else {
            Standing::Claims
        }
    }
}

/// A store's objects by name.
fn objects(dag: &Dag<ChainEvent>) -> BTreeMap<Hash, &Envelope> {
    dag.objects()
        .iter()
        .map(|(name, envelope)| (*name, envelope))
        .collect()
}

/// Each open task's basis: its price under its store's objectives, or its own fulfillment.
fn bases<'a>(
    open_tasks: &[OpenTask<'_>],
    prices: &'a BTreeMap<usize, BTreeMap<TodoId, Priced>>,
) -> Vec<Basis<'a>> {
    open_tasks
        .iter()
        .map(|open| {
            if open.role == Role::Situation {
                return Basis::Level(open.entry.value().ok().flatten());
            }
            prices
                .get(&open.place)
                .and_then(|prices| prices.get(&open.entry.key))
                .map_or_else(
                    || Basis::Own(open.entry.value().ok().flatten()),
                    |priced| Basis::Priced {
                        price: priced.price,
                        groups: &priced.groups,
                    },
                )
        })
        .collect()
}
