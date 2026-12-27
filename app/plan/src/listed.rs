//! The one list: every open task of every store the set holds, each row with its store and its
//! package, ordered by its reading under the waits ([`crate::waits`]), most urgent first. One
//! store's list is this list restricted to that store's rows. Each row is priced under an
//! [`Objective`] and under the root of its own store.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use prodrome_dag::dag::Dag;
use prodrome_dag::policy::Policy;
use prodrome_dag::{fold, registers};
use prodrome_data::event::{Hash, TodoId};
use prodrome_data::instant::instant_of;
use prodrome_data::policy::Standing;
use prodrome_data::schema::Schema;
use prodrome_fpl::fpl::{self, Instant, Stores};
use prodrome_reading::groups::{Groups, Located, Plan, located};
use prodrome_term::term::Term;
use prodrome_todo::group::Group;
use serde::Serialize;
use suzatary_base::chains::ChainName;
use suzatary_base::escape::string_text;
use suzatary_base::reference::{GenesisPrefix, GlobalTodo, Reference, TodoRef, mentions};
use suzatary_base::zone::{Moment, Zone};
use suzatary_record::decoration::records_of;
use suzatary_record::moves::moves_of;
use suzatary_record::record::{Authored, ChainEvent, Entry, Envelope, Record};
use suzatary_record::wire::Work;
use suzatary_signatures::chain_set::{ChainSet, NotAMember, home};

use crate::priced::{self, Objective, Price, Priced, Rows};
use crate::wait::{self, Held, Kept, Missing, Wait};
use crate::waits::{self, Reading};
use suzatary_record::role::Role;
use suzatary_todo::one_store::{self, Top, Unranked};
use suzatary_todo::shown::{OpenRow, open, open_row, percent};
use suzatary_todo::view::recalibrated;

/// One open task of the one list.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListRow {
    /// The store it lives in, by the name this deployment gives it.
    pub chain: ChainName,
    /// Its name in every store and on every deployment, its prodrome's whole genesis.
    #[serde(serialize_with = "spelled")]
    pub name: GlobalTodo,
    #[serde(flatten)]
    pub row: OpenRow,
    pub reading: Urgency,
    /// Its reading under the root of its own store, without the waits; the same as `reading`
    /// where the list is priced under each store's own root.
    pub own_root: Urgency,
    /// The situations of its store that it moves, in id order; none for a situation or a group.
    pub moves: Vec<String>,
    /// What it does for its goals: several in a conflict.
    pub works: Vec<Work>,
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
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type")]
pub enum Urgency {
    /// Its price against the plan orders it: the situations it moves are what it gains.
    Priced { price: f64 },
    /// Its deadline has passed, so no plan can do it and no price orders it. It stands below the
    /// numbered rows.
    Missed,
    /// It moves nothing, or its store has no one root, so it has no price. It stands below the
    /// numbered rows.
    Unpriced,
    /// Its store has groups and no one root, so nothing ranks it. It stands below the numbered
    /// rows.
    Unranked,
    /// It moves a situation, and the objective reaches no store that holds that situation, so it
    /// has no price under it. It stands below the numbered rows.
    Outside,
    /// A task that waits on it is more urgent, and its price orders this row.
    Raised { price: f64, by: TodoRef },
    /// A situation has no price: this is its level now, with what the work done since its judgment
    /// closed (`None` where it does not count), and it stands below the numbered rows.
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

/// The one list, the values of the groups of each store that has rows, every store that did not
/// read and why, and every wait it could not follow.
#[derive(Debug, Clone)]
pub struct Listed {
    pub rows: Vec<ListRow>,
    pub values: Vec<Values>,
    pub failed: Vec<NotAMember>,
    pub unresolved: Vec<Unresolved>,
}

/// The reading of the group that no group names.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Root {
    NoGoals,
    One(Value),
    Unranked(Unranked),
}

/// The values of one store's groups, read from its plan.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Values {
    pub chain: ChainName,
    pub root: Root,
    /// Every other group.
    pub components: Vec<Value>,
}

/// A group's reading: `None` where no member counts.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Value {
    pub id: String,
    pub reading: Option<f64>,
}

impl Values {
    fn of(chain: ChainName, top: Top, plan: &Plan, entries: &[Entry]) -> Values {
        let home = entries
            .first()
            .map_or(one_store::HOME, |first| located(first).0);
        let value = |id: &TodoId| Value {
            id: id.as_str().to_owned(),
            reading: plan.reading(&(home.clone(), id.clone())),
        };
        let root = match &top {
            Top::One(id) => Some(id),
            Top::NoGoals | Top::Unranked(_) => None,
        };
        Values {
            chain,
            components: entries
                .iter()
                .filter(|entry| entry.is_open() && plan.group(&located(entry)).is_some())
                .filter(|entry| root != Some(&entry.key))
                .map(|entry| value(&entry.key))
                .collect(),
            root: match top {
                Top::NoGoals => Root::NoGoals,
                Top::One(id) => Root::One(value(&id)),
                Top::Unranked(why) => Root::Unranked(why),
            },
        }
    }
}

/// The one list of `stores`, in their order, read through `set` and priced under `objective`. A
/// store absent from the set reads as no rows, and a wait into it moves nothing and is said in
/// `unresolved`. A deadline is a day in `zone`.
#[must_use]
pub fn listed(
    set: &ChainSet<'_>,
    stores: &[Store<'_>],
    objective: &Objective,
    zone: Zone,
) -> Listed {
    let now = set.instant();
    let mut failed = Vec::new();
    let mut read_stores = Vec::new();
    let mut holding = Held::default();
    for (place, store) in stores.iter().enumerate() {
        let read = set.held(store.chain).and_then(|chain| {
            let entries = set.entries(store.chain)?;
            let calibrated = recalibrated(&entries, &objects(chain.dag), chain.untrusted, now);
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
                                fold::read(stream, Some(now), &Believing(*untrusted))
                                    .records()
                                    .into_iter()
                                    .map(|(_, record)| record)
                                    .collect()
                            })
                            .unwrap_or_default();
                        Some(OpenTask {
                            place: *place,
                            store,
                            prodrome,
                            entry,
                            record,
                            role: Role::of(
                                record.payload.kind.as_str(),
                                one_store::in_force(entry),
                            ),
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
    let held: Vec<(usize, Rows<'_>)> = read_stores
        .iter()
        .filter_map(|(place, _, _, entries, _, _, _, env, _)| {
            let env = env.as_ref()?;
            Some((*place, Rows::new(entries, env)))
        })
        .collect();
    let own = owned(&held, stores, Moment { at: set.at(), zone });
    let own_bases = bases(&open_tasks, &own.levels, &own.prices);
    let bases = match objective {
        Objective::Own => own_bases.clone(),
        Objective::Under(node) => {
            let under = under(&held, set.stores(), node, now);
            bases(&open_tasks, &own.levels, &under)
        }
    };
    let values: Vec<Option<f64>> = bases.iter().map(Basis::value).collect();
    let (edges, unresolved) = followed(&open_tasks, &refs, &holding);
    let readings = waits::readings(&values, &edges);
    Listed {
        rows: ordered(open_tasks, &bases, &own_bases, readings, &refs, &own),
        values: own.values,
        failed,
        unresolved,
    }
}

/// What each store's own plan says, by the store's place in the list.
#[derive(Default)]
struct Owned {
    prices: BTreeMap<usize, Under>,
    /// The level of each todo that counts, which no objective changes.
    levels: BTreeMap<usize, BTreeMap<TodoId, f64>>,
    /// What each todo does for its goals.
    works: BTreeMap<usize, BTreeMap<TodoId, Vec<Work>>>,
    values: Vec<Values>,
}

fn owned(held: &[(usize, Rows<'_>)], stores: &[Store<'_>], moment: Moment) -> Owned {
    let now = instant_of(moment.at);
    let mut own = Owned::default();
    for (place, rows) in held {
        own.works.insert(*place, rows.works(moment));
        if let Some(plan) = rows.own(now) {
            let level = |entry: &Entry| Some((entry.key.clone(), plan.level(&located(entry))?));
            own.levels
                .insert(*place, rows.entries().iter().filter_map(level).collect());
            let top = rows.top(now);
            let under = match top {
                Top::NoGoals | Top::One(_) => {
                    Under::Priced(priced::priced(rows.entries(), &plan, now))
                }
                Top::Unranked(_) => Under::Unranked,
            };
            own.prices.insert(*place, under);
            own.values.push(Values::of(
                stores[*place].chain.clone(),
                top,
                &plan,
                rows.entries(),
            ));
        }
    }
    own
}

/// What an objective makes of the actions of one store.
enum Under {
    /// The price of each open todo that the plan prices.
    Priced(BTreeMap<TodoId, Priced>),
    /// The objective reaches no situation of the store.
    Outside,
    /// The objective is the store's own root, and it has groups and no one root.
    Unranked,
}

/// What `objective` makes of the actions of each store of `held`: its price where the objective's
/// tree names the store, and none where it does not.
fn under(
    held: &[(usize, Rows<'_>)],
    against: &Stores,
    objective: &Located,
    now: Instant,
) -> BTreeMap<usize, Under> {
    let rows: Vec<Rows<'_>> = held.iter().map(|(_, rows)| *rows).collect();
    let plan = priced::plan(&rows, against, objective, now);
    let reached = plan
        .as_ref()
        .map_or_else(BTreeSet::new, |plan| priced::reached(plan, objective));
    held.iter()
        .map(|(place, rows)| {
            let under = match (&plan, rows.entries().first().map(|entry| located(entry).0)) {
                (Some(plan), Some(home)) if reached.contains(&home) => {
                    Under::Priced(priced::priced(rows.entries(), plan, now))
                }
                _ => Under::Outside,
            };
            (*place, under)
        })
        .collect()
}

/// What a task's own reading is: a level or a price.
#[derive(Debug, Clone, Copy)]
enum Basis {
    /// A situation's level now: no price, so it orders no row.
    Level(Option<f64>),
    Priced(Price),
    /// It moves nothing, or its store has no one root.
    Unpriced,
    /// It moves a situation, and the objective reaches no store that holds one.
    Outside,
    /// Its store has no one root.
    Unranked,
}

impl Basis {
    fn value(&self) -> Option<f64> {
        match self {
            Basis::Priced(Price::Open(price)) => Some(*price),
            Basis::Level(_)
            | Basis::Priced(Price::Missed)
            | Basis::Unpriced
            | Basis::Outside
            | Basis::Unranked => None,
        }
    }
}

/// Each open task's row, ordered by its reading, most urgent first.
fn ordered(
    open_tasks: Vec<OpenTask<'_>>,
    bases: &[Basis],
    own_bases: &[Basis],
    readings: Vec<Reading>,
    refs: &[TodoRef],
    own: &Owned,
) -> Vec<ListRow> {
    let groups = groups_by_store(&open_tasks);
    let mut rows: Vec<(Option<f64>, usize, &Entry, ListRow)> = open_tasks
        .into_iter()
        .zip(bases.iter().zip(own_bases))
        .zip(readings)
        .map(|((open, (basis, own_basis)), reading)| {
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
                    own_root: urgency(Reading::Own, *own_basis, refs),
                    moves: moved(own.prices.get(&place), entry),
                    works: own
                        .works
                        .get(&place)
                        .and_then(|works| works.get(&entry.key))
                        .cloned()
                        .unwrap_or_default(),
                    composition: composition(role, one_store::in_force(entry)),
                    calibration,
                },
            )
        })
        .collect();
    // Restricted to one store whose readings are all its own, this order is `view::list_order`.
    rows.sort_by(|(x, a, left, _), (y, b, right, _)| {
        by_number(*x, *y)
            .then_with(|| a.cmp(b))
            .then_with(|| (&left.genesis, &left.key).cmp(&(&right.genesis, &right.key)))
    });
    rows.into_iter().map(|(.., row)| row).collect()
}

/// The situations a row is listed under: those its price reads, or, where its store is unranked
/// and nothing has a price, those its record names.
fn moved(own: Option<&Under>, entry: &Entry) -> Vec<String> {
    let spelled = |moves: &BTreeSet<TodoId>| moves.iter().map(|s| s.as_str().to_owned()).collect();
    match own {
        Some(Under::Unranked) => spelled(&moves_of(entry)),
        Some(Under::Priced(prices)) => prices
            .get(&entry.key)
            .map_or_else(Vec::new, |priced| spelled(&priced.moves)),
        Some(Under::Outside) | None => Vec::new(),
    }
}

/// The one list's order of two rows by the numbers their readings order by: the lower first,
/// and a row with no number below every row that has one.
#[must_use]
pub fn by_number(left: Option<f64>, right: Option<f64>) -> Ordering {
    match (left, right) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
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
                .map(|(entry, _)| (entry.key.clone(), one_store::in_force(entry)));
            (place, one_store::groups(terms))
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
    confirmed: Vec<&'a Record>,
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
            .flat_map(|record| mentions(&string_text(record.waiting_on.as_str())))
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

fn composition(role: Role, term: &Term) -> Composition {
    match role {
        Role::Situation => Composition::Situation,
        Role::Action => Composition::Leaf,
        Role::Component => {
            Group::of_term(term).map_or(Composition::Leaf, |group| Composition::Group {
                rule: group.rule(),
                members: group
                    .edges()
                    .iter()
                    .map(|edge| edge.member.to_string())
                    .collect(),
            })
        }
    }
}

fn urgency(reading: Reading, basis: Basis, refs: &[TodoRef]) -> Urgency {
    match (reading, basis) {
        (_, Basis::Level(level)) => Urgency::Level {
            level: level.map(percent),
        },
        (Reading::Own, Basis::Unpriced) => Urgency::Unpriced,
        (Reading::Own, Basis::Outside) => Urgency::Outside,
        (Reading::Own, Basis::Unranked) => Urgency::Unranked,
        (Reading::Own, Basis::Priced(Price::Open(price))) => Urgency::Priced { price },
        (Reading::Own, Basis::Priced(Price::Missed)) => Urgency::Missed,
        (Reading::Raised { value, by }, _) => Urgency::Raised {
            price: value,
            by: refs[by].clone(),
        },
    }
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

/// Each open task's basis: a situation's level, or a todo's price under `under`, none where it
/// moves nothing or its store has no one root, and outside where the objective does not reach its store.
fn bases(
    open_tasks: &[OpenTask<'_>],
    levels: &BTreeMap<usize, BTreeMap<TodoId, f64>>,
    under: &BTreeMap<usize, Under>,
) -> Vec<Basis> {
    open_tasks
        .iter()
        .map(|open| {
            if open.role == Role::Situation {
                let level = levels
                    .get(&open.place)
                    .and_then(|levels| levels.get(&open.entry.key));
                return Basis::Level(level.copied());
            }
            match under.get(&open.place) {
                Some(Under::Priced(prices)) => prices
                    .get(&open.entry.key)
                    .map_or(Basis::Unpriced, |priced| Basis::Priced(priced.price)),
                Some(Under::Outside) if !moves_of(open.entry).is_empty() => Basis::Outside,
                Some(Under::Unranked) => Basis::Unranked,
                Some(Under::Outside) | None => Basis::Unpriced,
            }
        })
        .collect()
}
