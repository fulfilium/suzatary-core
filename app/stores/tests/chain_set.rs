use std::collections::BTreeMap as Specs;
use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::{Envelope, Hash, mk_sealed, seal_hash};
use prodrome_data::literal::Datetime;
use prodrome_fpl::fpl;
use prodrome_reading::sides::Sided as _;
use prodrome_term::fpl::{Env, mk_flat, mk_ref_in};
use prodrome_term::term::Term;
use prodrome_todo::event::{mk_entry_revised, mk_spec_revised};

use prodrome_dag::dag::Dag;
use prodrome_data::policy::Untrusted;
use prodrome_fpl::observe::{NextChange, Observation};
use suzatary_base::chains::ChainName;
use suzatary_record::record::{ChainEvent, TodoEvent, chain_vocabulary, stored};
use suzatary_signatures::chain_set::*;
use suzatary_store::store::Prodrome as _;
use suzatary_store::store::Reads as _;
use suzatary_stores::stores::InMemory;

type Objects = Vec<(Hash, Envelope<ChainEvent>)>;

fn at(hour: u32) -> Datetime {
    Datetime::new(2026, 10, 4, hour, 0, 0, 0).expect("an instant")
}

fn spec(todo: &str, term: Term, hour: u32) -> TodoEvent {
    mk_spec_revised(todo, at(hour), "ada", term, "").expect("an event")
}

fn priced(todo: &str, value: f64, hour: u32) -> TodoEvent {
    spec(todo, mk_flat(value).expect("a flat"), hour)
}

fn name(text: &str) -> ChainName {
    ChainName::new(text).expect("a slug")
}

fn legacy(events: Vec<TodoEvent>) -> Objects {
    let mut objects: Objects = Vec::new();
    for event in events {
        let object = mk_sealed(objects.last().map(|(name, _)| *name), stored(event));
        objects.push((seal_hash(&object), object));
    }
    objects
}

fn begun(events: Vec<TodoEvent>) -> Objects {
    let store = InMemory::<ChainEvent>::at(chain_vocabulary());
    for event in events {
        store.append(stored(event)).expect("appends");
    }
    store.objects().expect("reads")
}

fn two_geneses() -> Objects {
    ["one", "two"]
        .into_iter()
        .map(|label| {
            let genesis: Envelope<ChainEvent> = Envelope::Genesis(
                prodrome_data::genesis::mk_genesis(label, &"0".repeat(32)).expect("a genesis"),
            );
            (seal_hash(&genesis), genesis)
        })
        .collect()
}

fn read(chains: Vec<(&str, Objects)>, untrusted: &Untrusted) -> Read {
    Read::of_objects(
        chains
            .into_iter()
            .map(|(chain, objects)| (name(chain), untrusted.clone(), objects)),
    )
}

fn readings_of(events: Vec<TodoEvent>) -> Readings {
    let dag = Dag::from_iter(begun(events));
    let sides = dag.nodes().map(ChainEvent::sides).expect("sides");
    Readings::of(std::sync::Arc::new(Content {
        name: name("life"),
        untrusted: Untrusted::none(),
        dag,
        sides,
    }))
}

/// What `RefIn(store, todo)` reads through `set` at its instant.
fn through(set: &ChainSet<'_>, store: &str, todo: &str) -> Option<f64> {
    let term: Term = mk_ref_in(store.to_owned(), todo.to_owned()).expect("a reference");
    match fpl::link_term(&term, &fpl::Prodrome::Legacy, set.stores())
        .fulfillment(set.instant(), &Env::new())
    {
        fpl::Standing::Term(value) => value,
        other => panic!("{other:?}: the reference does not read a value"),
    }
}

fn row(set: &ChainSet<'_>, chain: &str, todo: &str) -> Option<f64> {
    set.entries(&name(chain))
        .expect("rows")
        .iter()
        .find(|row| row.key.as_str() == todo)
        .and_then(|row| row.value().expect("links"))
}

/// A legacy chain and a chain a `Genesis` begins are both members, each by its name.
#[test]
fn every_chain_is_a_member_by_its_name() {
    let project = begun(vec![priced("alpha", 0.6, 1)]);
    let genesis = Dag::from_iter(project.clone()).geneses().into_iter().next();
    let chains = read(
        vec![
            ("life", legacy(vec![priced("permit", 0.3, 1)])),
            ("suzatary", project),
        ],
        &Untrusted::none(),
    );
    let set = chains.set(at(2));
    assert_eq!(through(&set, "life", "permit"), Some(0.3));
    assert_eq!(through(&set, "suzatary", "alpha"), Some(0.6));
    assert_eq!(through(&set, "life", "alpha"), None, "another chain's todo");
    assert_eq!(
        through(&set, "elsewhere", "permit"),
        None,
        "a chain not held"
    );
    let genesis = genesis.expect("begun");
    assert_eq!(
        through(&set, &genesis.to_hex(), "alpha"),
        Some(0.6),
        "a member by its genesis too"
    );
}

/// Each chain is read under its own policy: an untrusted writer prices nothing in its chain.
#[test]
fn each_chain_reads_under_its_own_policy() {
    let mut life = legacy(vec![priced("permit", 0.3, 1)]);
    let claimed = mk_sealed(
        Some(life[0].0),
        stored(
            mk_spec_revised("permit", at(2), "triage", mk_flat(0.1).expect("a flat"), "")
                .expect("an event"),
        ),
    );
    life.push((seal_hash(&claimed), claimed));
    let read_under = |untrusted: &Untrusted| {
        let chains = read(vec![("life", life.clone())], untrusted);
        through(&chains.set(at(3)), "life", "permit")
    };
    assert_eq!(read_under(&Untrusted::none()), Some(0.1));
    let triage = prodrome_data::event::Actor::new("triage").expect("an actor");
    assert_eq!(read_under(&Untrusted::of([triage])), Some(0.3));
}

/// A chain holding two geneses is no member: it is held as that failure, a reference into it
/// reads `∅`, and no other chain's price moves.
#[test]
fn a_broken_member_moves_nothing_that_does_not_refer_into_it() {
    assert_eq!(home(&Dag::from_iter(two_geneses())), Err(2));
    let life = legacy(vec![
        priced("permit", 0.3, 1),
        spec(
            "fee",
            fpl::mk_offset(
                0.1,
                mk_ref_in("broken".to_owned(), "x".to_owned()).expect("a ref"),
            )
            .expect("an offset"),
            1,
        ),
    ]);
    let none = Untrusted::none();
    let alone = read(vec![("life", life.clone())], &none);
    let beside = read(vec![("life", life), ("broken", two_geneses())], &none);
    let (alone, beside) = (alone.set(at(2)), beside.set(at(2)));
    assert_eq!(
        row(&beside, "life", "permit"),
        row(&alone, "life", "permit")
    );
    assert_eq!(row(&beside, "life", "fee"), row(&alone, "life", "fee"));
    assert_eq!(through(&beside, "broken", "x"), None);
    assert!(matches!(
        beside.failures().collect::<Vec<_>>().as_slice(),
        [NotAMember::Several(_, 2)]
    ));
}

/// A chain whose policy alone moved is read again, as a fresh read under that policy reads
/// it: who is believed is part of what the reading is of.
#[test]
fn a_policy_that_moved_is_a_new_reading() {
    let store = InMemory::<ChainEvent>::at(chain_vocabulary());
    store
        .append(stored(priced("permit", 0.3, 1)))
        .expect("appends");
    store
        .append(stored(
            mk_spec_revised("permit", at(2), "triage", mk_flat(0.1).expect("a flat"), "")
                .expect("an event"),
        ))
        .expect("appends");
    let triage = prodrome_data::event::Actor::new("triage").expect("an actor");
    let policy = |untrusted: Untrusted| suzatary_base::chains::ChainPolicy {
        name: name("life"),
        untrusted,
        roster: std::collections::BTreeSet::new(),
        root: suzatary_connect::cast::keys::root(),
        naming: suzatary_base::chains::Naming::AsActs,
    };
    let (open, closed) = (policy(Untrusted::none()), policy(Untrusted::of([triage])));
    let of = |policy| {
        [(
            policy,
            &store as &dyn suzatary_store::store::Prodrome<ChainEvent>,
        )]
    };
    let first = Read::of_stores(of(&open));
    let second = first.moved(of(&closed));
    assert!(!second.shares(&first, &open.name), "the policy moved");
    let fresh = Read::of_stores(of(&closed));
    assert_eq!(
        through(&second.set(at(3)), "life", "permit"),
        through(&fresh.set(at(3)), "life", "permit")
    );
    assert_eq!(through(&second.set(at(3)), "life", "permit"), Some(0.3));
    assert_eq!(through(&first.set(at(3)), "life", "permit"), Some(0.1));
}

// --- The clock, observed ----------------------------------------------------

fn hours_after(base: Datetime, hours: f64) -> Datetime {
    // Whole microseconds, the evaluator's grain.
    #[allow(clippy::cast_possible_truncation)]
    let us = (hours * 3_600_000_000.0) as i64;
    fpl::datetime_of(fpl::instant_of(base) + chrono::Duration::microseconds(us))
        .expect("an instant")
}

/// Every row of `chain` at `t`, as a whole percent shows it.
fn shown(read: &Read, chain: &str, t: Datetime) -> Specs<String, Option<u32>> {
    let set = read.set(t);
    set.entries(&name(chain))
        .expect("rows")
        .iter()
        .map(|row| {
            let value = row.value().expect("links");
            (
                row.key.as_str().to_owned(),
                Observation::PERCENT.observe(value),
            )
        })
        .collect()
}

fn next(read: &Read, chain: &str, t: Datetime) -> NextChange {
    let set = read.set(t);
    let rows = set.entries(&name(chain)).expect("rows");
    set.next(&name(chain), &rows, Observation::PERCENT)
        .expect("held")
}

/// One todo's price, by shape: a decay over its own window, the exact fragment, or one the
/// core searches, as the live chains hold them (a `Conj` of two, a `Recur`
/// of its own tendings, a `Within` that widens the span).
fn priced_as(todo: &str, shape: u8, lead: f64, start: f64, end: f64) -> Term {
    let decay = |lead: f64| {
        fpl::mk_decay(
            start,
            end,
            fpl::instant_of(hours_after(at(0), 2.0 * lead)),
            chrono::Duration::hours(1)
                + (fpl::instant_of(hours_after(at(0), lead)) - fpl::instant_of(at(0))),
            None,
        )
        .expect("a decay")
    };
    match shape {
        0 => decay(lead),
        1 => fpl::mk_conj(vec![decay(lead), decay(lead / 2.0)], -4.0).expect("a conj"),
        2 => fpl::mk_recur(
            todo.to_owned(),
            fpl::instant_of(at(0)),
            decay(lead),
            decay(lead),
        )
        .expect("a recur"),
        _ => fpl::mk_within(chrono::Duration::hours(6), -4.0, decay(lead)).expect("a within"),
    }
}

/// Todos priced over windows of their own, each read through a reference from the other
/// chain too, so a row priced through the set is scheduled as it is priced.
fn pricing(todos: &[(u8, f64, f64, f64)]) -> Read {
    let events = todos
        .iter()
        .enumerate()
        .map(|(i, &(shape, lead, start, end))| {
            let todo = format!("t{i}");
            spec(&todo, priced_as(&todo, shape, lead, start, end), 0)
        })
        .collect();
    let follows = mk_ref_in("life".to_owned(), "t0".to_owned()).expect("a reference");
    read(
        vec![
            ("life", legacy(events)),
            ("suzatary", begun(vec![spec("follows", follows, 0)])),
        ],
        &Untrusted::none(),
    )
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(64))]

    /// Between the instant a set is read at and its next change, every row of either chain
    /// reads the same whole percent, whatever the clock says, and at that change a row
    /// reads another.
    #[test]
    fn between_two_observed_changes_every_row_reads_the_same(
        todos in proptest::collection::vec((0u8..4, 1.0f64..48.0, 0.0f64..0.98, 0.0f64..0.9), 1..5),
        from in 0.0f64..120.0,
        within in 0.0f64..1.0,
    ) {
        let read = pricing(&todos);
        let t0 = hours_after(at(0), from);
        for chain in ["life", "suzatary"] {
            let before = shown(&read, chain, t0);
            let answer = next(&read, chain, t0);
            proptest::prop_assert!(answer.exact);
            let Some(changes) = answer.at else {
                // Never again: a thousand days on reads the same.
                proptest::prop_assert_eq!(&shown(&read, chain, hours_after(t0, 24_000.0 * within)), &before);
                continue;
            };
            let span = (changes - fpl::instant_of(t0)).num_microseconds().expect("a span");
            proptest::prop_assert!(span > 0, "a change after the instant");
            #[allow(clippy::cast_precision_loss)]
            let t = hours_after(t0, within * (span - 1) as f64 / 3_600_000_000.0);
            proptest::prop_assert_eq!(&shown(&read, chain, t), &before);
            let then = fpl::datetime_of(changes).expect("an instant");
            proptest::prop_assert_ne!(&shown(&read, chain, then), &before);
        }
    }
}

/// An object stamped after the instant is not yet believed, so the reading moves at its
/// stamp even where no price moves with the clock.
#[test]
fn a_stamp_not_yet_believed_is_a_change() {
    let chains = read(
        vec![
            ("life", legacy(vec![priced("permit", 0.3, 1)])),
            (
                "suzatary",
                begun(vec![priced("alpha", 0.6, 1), priced("alpha", 0.4, 9)]),
            ),
        ],
        &Untrusted::none(),
    );
    assert_eq!(
        next(&chains, "life", at(2)),
        NextChange {
            at: Some(fpl::instant_of(at(9))),
            exact: true
        }
    );
    assert_eq!(
        next(&chains, "life", at(10)).at,
        None,
        "flat, and every stamp believed"
    );
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(64))]

    /// `next` is the earliest answer of every row and every later stamp, whatever order the
    /// shapes come in; a row that cannot answer sooner is never asked.
    #[test]
    fn next_is_the_meet_of_every_rows_answer(
        todos in proptest::collection::vec((0u8..4, 1.0f64..48.0, 0.0f64..0.98, 0.0f64..0.9), 1..8),
        from in 0.0f64..120.0,
    ) {
        let read = pricing(&todos);
        let t0 = hours_after(at(0), from);
        let set = read.set(t0);
        let life = name("life");
        let rows = set.entries(&life).expect("rows");
        let by_row = rows.iter().fold(
            set.next(&life, &[], Observation::PERCENT).expect("held"),
            |first, row| {
                let own = set
                    .next_change(&life, row, Observation::PERCENT)
                    .expect("held")
                    .expect("a row of the chain links");
                first.sooner(own)
            },
        );
        proptest::prop_assert_eq!(set.next(&life, &rows, Observation::PERCENT).expect("held"), by_row);
    }
}

/// The cost of `next` per row shape over about 150 todos, printed, not asserted:
/// `cargo test --release -p suzatary-stores --test all chain_set -- --ignored --nocapture`
#[test]
#[ignore = "a measurement, printed, not a law"]
fn measure_next_per_row_shape() {
    for shape in 0u8..4 {
        let todos: Vec<(u8, f64, f64, f64)> = (0..150)
            .map(|i| (shape, 1.0 + f64::from(i) * 0.3, 0.05, 0.9))
            .collect();
        let read = pricing(&todos);
        let set = read.set(at(0));
        let life = name("life");
        let rows = set.entries(&life).expect("rows");
        let started = std::time::Instant::now();
        let answer = set.next(&life, &rows, Observation::PERCENT).expect("held");
        eprintln!(
            "shape {shape}: next over {} rows {:?} {answer:?}",
            rows.len(),
            started.elapsed()
        );
        let started = std::time::Instant::now();
        for row in &rows {
            let _ = set.next_change(&life, row, Observation::PERCENT);
        }
        eprintln!(
            "shape {shape}: every row's own next_change {:?}",
            started.elapsed()
        );
    }
}

proptest::proptest! {
    /// A chain's kept memo serves every instant from one event to the next: asked in any order, each
    /// instant reads rows, prices and noted words as a fresh read does, over a history of ten
    /// rewrites per todo whose prices move with the instant.
    #[test]
    fn a_kept_memo_reads_each_instant_as_a_fresh_one_does(
        asked in proptest::collection::vec(
            (0u32..23, proptest::strategy::Strategy::prop_shuffle(proptest::strategy::Just(vec![0u8, 1, 2, 3]))),
            1..12,
        )
    ) {
        let entry = Hash::new("a".repeat(64)).expect("a name");
        let events = (0..10u32)
            .flat_map(|n| {
                let hour = 1 + 2 * n;
                ["alpha", "beta"].into_iter().flat_map(move |todo| {
                    let words = format!("{todo} at {hour}h");
                    [
                        spec(todo, priced_as(todo, 0, f64::from(hour), 0.2, 0.9), hour),
                        mk_entry_revised(todo, at(hour), "ada", entry, "note", &words, "in_force", "")
                            .expect("an entry"),
                    ]
                })
            })
            .collect();
        let objects = begun(events);
        // A chain no genesis begins, which no member of the set prices.
        let old = legacy(
            (0..10u32)
                .map(|n| spec("gamma", priced_as("gamma", 0, f64::from(1 + 2 * n), 0.2, 0.9), 1 + 2 * n))
                .collect(),
        );
        let untrusted = Untrusted::none();
        let chains = || vec![("life", objects.clone()), ("old", old.clone())];
        let kept = read(chains(), &untrusted);
        let life = name("life");
        for (hour, order) in asked {
            let fresh = read(chains(), &untrusted);
            let (kept, fresh) = (kept.set(at(hour)), fresh.set(at(hour)));
            // Each ask in the instant's own order: no ask may change what another reads.
            for ask in order {
                match ask {
                    0 => for chain in ["life", "old"] {
                        proptest::prop_assert_eq!(
                            kept.entries(&name(chain)).expect("rows"),
                            fresh.entries(&name(chain)).expect("rows"),
                            "{} rows at {}h", chain, hour
                        );
                    },
                    1 => proptest::prop_assert_eq!(
                        kept.noted(&life).expect("held"),
                        fresh.noted(&life).expect("held"),
                        "noted at {}h", hour
                    ),
                    2 => proptest::prop_assert_eq!(
                        kept.env(&life).expect("held"),
                        fresh.env(&life).expect("held"),
                        "env at {}h", hour
                    ),
                    _ => {
                        let rows = fresh.entries(&life).expect("rows");
                        proptest::prop_assert_eq!(
                            kept.next(&life, &rows, Observation::PERCENT).expect("held"),
                            fresh.next(&life, &rows, Observation::PERCENT).expect("held"),
                            "next at {}h", hour
                        );
                    }
                }
            }
        }
    }

    /// A write to one chain re-reads that chain alone: the other is the earlier read's own, its
    /// readings kept, and the set reads at every instant, in any order, as a fresh read of both
    /// stores does.
    #[test]
    fn a_write_to_one_chain_rereads_that_chain_alone(
        written in 3u32..22,
        asked in proptest::collection::vec(0u32..24, 1..8)
    ) {
        let policy = |chain: &str| suzatary_base::chains::ChainPolicy {
            name: name(chain),
            untrusted: Untrusted::none(),
            roster: std::collections::BTreeSet::new(),
            root: suzatary_connect::cast::keys::root(),
            naming: suzatary_base::chains::Naming::AsActs,
        };
        let (life, project) = (policy("life"), policy("suzatary"));
        let (life_store, project_store) = (
            InMemory::<ChainEvent>::at(chain_vocabulary()).labelled("life"),
            InMemory::<ChainEvent>::at(chain_vocabulary()).labelled("suzatary"),
        );
        let term = fpl::mk_offset(
            0.1,
            mk_ref_in("suzatary".to_owned(), "alpha".to_owned()).expect("a ref"),
        )
        .expect("an offset");
        life_store
            .append(stored(spec("permit", term, 1)))
            .expect("appends");
        project_store
            .append(stored(priced("alpha", 0.6, 1)))
            .expect("appends");
        let stores = || {
            [
                (
                    &life,
                    &life_store as &dyn suzatary_store::store::Prodrome<ChainEvent>,
                ),
                (
                    &project,
                    &project_store as &dyn suzatary_store::store::Prodrome<ChainEvent>,
                ),
            ]
        };
        let first = Read::of_stores(stores());
        let before = row(&first.set(at(2)), "life", "permit");
        project_store
            .append(stored(priced("alpha", 0.2, written)))
            .expect("appends");
        let second = first.moved(stores());
        proptest::prop_assert!(second.shares(&first, &life.name), "life did not move");
        proptest::prop_assert!(!second.shares(&first, &project.name), "the project did");
        let fresh = Read::of_stores(stores());
        for hour in asked {
            for _ in 0..2 {
                proptest::prop_assert_eq!(
                    row(&second.set(at(hour)), "life", "permit"),
                    row(&fresh.set(at(hour)), "life", "permit"),
                    "at {}h", hour
                );
            }
        }
        proptest::prop_assert_eq!(row(&second.set(at(2)), "life", "permit"), before);
    }

    /// Two instants share a memo exactly when they share the end of their stretch.
    #[test]
    fn one_stretch_is_one_reading(
        hours in proptest::collection::btree_set(1u32..22, 1..8),
        first in 0u32..23,
        second in 0u32..23,
    ) {
        let readings = readings_of(
            hours.iter().map(|hour| priced("alpha", 0.5, *hour)).collect(),
        );
        let (one, end_one) = readings.stretch(at(first));
        let (other, end_other) = readings.stretch(at(second));
        proptest::prop_assert_eq!(std::ptr::eq(one, other), end_one == end_other);
    }

    /// A stretch ends at the first event date after the instant.
    #[test]
    fn a_stretch_ends_at_the_next_event_date(
        hours in proptest::collection::btree_set(1u32..22, 1..8),
        asked in 0u32..23,
    ) {
        let readings = readings_of(
            hours.iter().map(|hour| priced("alpha", 0.5, *hour)).collect(),
        );
        let next = hours.iter().copied().find(|hour| *hour > asked).map(at);
        proptest::prop_assert_eq!(readings.stretch(at(asked)).1, next);
    }
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(64))]

    /// The set ends at the earliest end of its members' stretches.
    #[test]
    fn the_sets_end_is_the_earliest_member_end(
        life in proptest::collection::btree_set(1u32..22, 1..6),
        project in proptest::collection::btree_set(1u32..22, 1..6),
        asked in 0u32..23,
    ) {
        let events = |hours: &std::collections::BTreeSet<u32>| -> Vec<TodoEvent> {
            hours.iter().map(|hour| priced("alpha", 0.5, *hour)).collect()
        };
        let read = read(
            vec![("life", begun(events(&life))), ("suzatary", begun(events(&project)))],
            &Untrusted::none(),
        );
        let set = read.set(at(asked));
        let answer = set.next(&name("life"), &[], Observation::PERCENT).expect("held");
        let ends = [&life, &project].map(|hours| readings_of(events(hours)).stretch(at(asked)).1);
        let by_stretch = NextChange {
            at: ends.into_iter().flatten().min().map(fpl::instant_of),
            exact: true,
        };
        proptest::prop_assert_eq!(answer, by_stretch);
    }
}

/// What a todo of [`a_chain_reads_the_same_without_the_chains_it_does_not_name`] refers to: a
/// flat value of its own, a chain by its name, by the genesis it begins with, or one nobody has.
#[derive(Debug, Clone, Copy)]
enum Names {
    Nothing,
    ByName(usize),
    ByGenesis(usize),
    NoName,
    NoGenesis,
}

const CHAINS: [&str; 3] = ["life", "other", "third"];

fn names() -> impl proptest::strategy::Strategy<Value = Names> {
    use proptest::strategy::Strategy as _;
    proptest::prop_oneof![
        4 => proptest::strategy::Just(Names::Nothing),
        2 => (0..CHAINS.len()).prop_map(Names::ByName),
        1 => (0..CHAINS.len()).prop_map(Names::ByGenesis),
        1 => proptest::strategy::Just(Names::NoName),
        1 => proptest::strategy::Just(Names::NoGenesis),
    ]
}

/// The three chains, each todo's term naming what its choice says. A genesis is known only once its
/// chain is made, so a reference by genesis to a chain made later names that chain by its name.
fn naming(todos: &[Vec<(Names, u32, u8)>]) -> Vec<Readings> {
    let mut geneses: BTreeMap<usize, Hash> = BTreeMap::new();
    let mut made = BTreeMap::new();
    for (chain, choices) in todos.iter().enumerate().rev() {
        let events = choices
            .iter()
            .enumerate()
            .map(|(i, (named, hour, target))| {
                let target = format!("t{target}");
                let reference = |store: String| mk_ref_in(store, target.clone()).expect("a ref");
                let term = match *named {
                    Names::Nothing => mk_flat(0.25 * f64::from(*hour % 4)).expect("a flat"),
                    Names::ByName(c) => reference(CHAINS[c].to_owned()),
                    Names::ByGenesis(c) => reference(
                        geneses
                            .get(&c)
                            .map_or_else(|| CHAINS[c].to_owned(), |g| g.to_hex()),
                    ),
                    Names::NoName => reference("elsewhere".to_owned()),
                    Names::NoGenesis => reference("0".repeat(64)),
                };
                spec(&format!("t{i}"), term, *hour)
            })
            .collect();
        let dag = Dag::from_iter(begun(events));
        geneses.extend(dag.geneses().into_iter().next().map(|g| (chain, g)));
        let sides = dag.nodes().map(ChainEvent::sides).expect("sides");
        made.insert(
            chain,
            Readings::of(std::sync::Arc::new(Content {
                name: name(CHAINS[chain]),
                untrusted: Untrusted::none(),
                dag,
                sides,
            })),
        );
    }
    made.into_values().collect()
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(64))]

    /// Holding only the chains a reading reads, found one round at a time as a tab finds them,
    /// gives the rows and the levels the set of every chain gives.
    #[test]
    fn a_chain_reads_the_same_without_the_chains_it_does_not_name(
        todos in proptest::collection::vec(
            proptest::collection::vec((names(), 1u32..12, 0u8..4), 0..4),
            CHAINS.len(),
        ),
        asked in 0u32..14,
    ) {
        let chains = naming(&todos);
        let known: BTreeSet<ChainName> = CHAINS.iter().map(|c| name(c)).collect();
        let when = at(asked);
        let all: Vec<&Readings> = chains.iter().collect();
        let full = ChainSet::read(all.iter().copied(), when);
        for chain in &known {
            let mut held: Vec<&Readings> = Vec::new();
            let read = loop {
                let read = reads(chain, Some(when), &known, &held);
                let next: Vec<&Readings> = all
                    .iter()
                    .copied()
                    .filter(|r| read.contains(r.held().name))
                    .collect();
                if next.len() == held.len() {
                    break ChainSet::read(held.iter().copied(), when);
                }
                held = next;
            };
            let rows = full.entries(chain).expect("rows");
            let few = read.entries(chain).expect("rows");
            proptest::prop_assert_eq!(format!("{few:?}"), format!("{rows:?}"));
            proptest::prop_assert_eq!(
                format!("{:?}", read.levels(chain, &few).expect("levels")),
                format!("{:?}", full.levels(chain, &rows).expect("levels"))
            );
            // A chain not read can only bring the next change forward, and moves no row when it does.
            let sooner = full.next(chain, &rows, Observation::PERCENT).expect("held").at;
            let later = read.next(chain, &few, Observation::PERCENT).expect("held").at;
            proptest::prop_assert!(later.is_none_or(|later| sooner.is_some_and(|sooner| sooner <= later)));
        }
    }
}
