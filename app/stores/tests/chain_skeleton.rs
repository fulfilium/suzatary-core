//! LAZYSYNC §5 over a chain: a device holding a chain's skeleton and some of its content answers
//! what the box's whole pull would answer at the same skeleton, or says what it waits for.

use std::collections::BTreeSet;

use prodrome_data::event::{
    Envelope, Hash, canonical_envelope, mk_sealed, parse_envelope, seal_hash,
};
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_term::fpl::mk_flat;
use prodrome_term::term::Term;
use prodrome_todo::event::{
    mk_cancelled, mk_completed, mk_created, mk_reopened, mk_spec_revised, mk_tended,
};
use proptest::prelude::*;
use suzatary_base::chains::ChainName;
use suzatary_record::record::{
    ChainEvent, MarkupSource, TodoEvent, chain_vocabulary, mk_authored, stored,
};
use suzatary_signatures::chain_set::Read;
use suzatary_signatures::chain_skeleton::{ChainHeader, chain_node, lacking_first, standing};
use suzatary_skeleton::node::Parts;
use suzatary_skeleton::prints::Prints;
use suzatary_skeleton::reading::Standing;
use suzatary_skeleton::replica::{Answer, Skeleton};
use suzatary_skeleton::wire::{Frontier, Heads, SinceRead};
use suzatary_store::replica::held::Node as _;

const TODOS: [&str; 3] = ["alpha", "beta", "gamma"];

fn at(minute: u32) -> Datetime {
    Datetime::new(2026, 10, 4, 9, minute, 0, 0).expect("an instant")
}

/// One event of a todo: the kind says which register it writes.
#[derive(Debug, Clone)]
enum Act {
    Created,
    Completed,
    Cancelled,
    Reopened,
    Tended,
    Spec(u8),
    Authored(Option<u8>),
}

fn term(value: u8) -> Term {
    mk_flat(f64::from(value) / 10.0).expect("a flat")
}

fn event(todo: &str, act: &Act, minute: u32) -> TodoEvent {
    let (at, actor) = (at(minute), "ada");
    match act {
        Act::Created => mk_created(todo, at, actor, "", ""),
        Act::Completed => mk_completed(todo, at, actor, ""),
        Act::Cancelled => mk_cancelled(todo, at, actor, ""),
        Act::Reopened => mk_reopened(todo, at, actor, ""),
        Act::Tended => mk_tended(todo, at, actor, ""),
        Act::Spec(value) => mk_spec_revised(todo, at, actor, term(*value), ""),
        Act::Authored(spec) => mk_authored(
            todo,
            at,
            actor,
            "todo",
            at,
            MarkupSource::from_chain(&format!("{todo} at {minute}")),
            spec.map_or_else(prodrome_term::fpl::mk_absent, term),
            Vec::new(),
            "",
            "",
            MarkupSource::empty(),
            None,
            Vec::new(),
            Vec::new(),
            "",
        ),
    }
    .expect("an event")
}

fn act() -> impl Strategy<Value = Act> {
    prop_oneof![
        Just(Act::Created),
        Just(Act::Completed),
        Just(Act::Cancelled),
        Just(Act::Reopened),
        Just(Act::Tended),
        (1u8..10).prop_map(Act::Spec),
        prop::option::of(1u8..10).prop_map(Act::Authored),
    ]
}

fn store() -> impl Strategy<Value = Vec<(usize, Act, usize)>> {
    prop::collection::vec((0..TODOS.len(), act(), any::<usize>()), 1..14)
}

/// The objects of the store, parents first; each rests on one object already made, so the store
/// forks and a register has a frontier of more than one write.
fn objects(acts: &[(usize, Act, usize)]) -> Vec<(Hash, Envelope<ChainEvent>)> {
    let mut made: Vec<(Hash, Envelope<ChainEvent>)> = Vec::new();
    for (minute, (todo, act, pick)) in (0u32..).zip(acts) {
        let parent = (!made.is_empty()).then(|| made[pick % made.len()].0.clone());
        let object = mk_sealed(parent, stored(event(TODOS[*todo], act, minute)));
        let name = seal_hash(&object);
        if made.iter().all(|(held, _)| *held != name) {
            made.push((name, object));
        }
    }
    made
}

/// The device that heard the box's whole skeleton, holding the literals `held` says.
fn device(
    objects: &[(Hash, Envelope<ChainEvent>)],
    held: &[bool],
) -> (Skeleton<ChainHeader>, Prints) {
    let named: BTreeSet<Hash> = objects
        .iter()
        .flat_map(|(_, o)| prodrome_data::event::parents_of(o).clone())
        .collect();
    let heads = objects
        .iter()
        .map(|(name, _)| name)
        .filter(|name| !named.contains(name))
        .map(|name| name.as_str().to_owned())
        .collect();
    let nodes: Vec<Parts<ChainHeader>> = objects
        .iter()
        .map(|(name, object)| {
            let node = chain_node(name, object, canonical_envelope(object).len());
            Parts {
                hash: node.hash,
                parents: node.parents,
                size: node.size,
                header: node.header,
            }
        })
        .collect();
    let mut skeleton = Skeleton::default();
    skeleton
        .piece(
            Answer {
                heads: Heads::These { heads },
                geneses: Vec::new(),
                epoch: 1,
                nodes,
                since: SinceRead::Unknown,
                frontier: Frontier {
                    digest: "a".repeat(64),
                    count: objects.len(),
                },
            },
            0,
        )
        .expect("an answer");
    skeleton.land();
    let mut prints = Prints::default();
    let literals = objects
        .iter()
        .zip(held.iter().cycle())
        .filter(|(_, held)| **held)
        .map(|((name, object), _)| (name.clone(), canonical_envelope(object)));
    prints.hold(literals, &BTreeSet::new());
    (skeleton, prints)
}

/// What a fold reads of the literals: every todo's price, as the box's whole pull reads them.
fn priced(literals: &[(&Hash, &str)]) -> Vec<(String, Option<f64>)> {
    let name = ChainName::new("life").expect("a slug");
    let objects: Vec<(Hash, Envelope<ChainEvent>)> = literals
        .iter()
        .map(|(name, literal)| {
            (
                (*name).clone(),
                parse_envelope::<ChainEvent>(&chain_vocabulary(), literal)
                    .expect("a print the box made"),
            )
        })
        .collect();
    let read = Read::of_objects([(name.clone(), Untrusted::none(), objects)]);
    let set = read.set(at(59));
    set.entries(&name)
        .expect("rows")
        .iter()
        .map(|row| (row.key.as_str().to_owned(), row.value().expect("links")))
        .collect()
}

proptest! {
    /// A reading over the skeleton and some content is the whole pull's reading, or names the
    /// content it waits for, and it waits for exactly what is not held; what it fetches first and
    /// then is all of it, each once.
    #[test]
    fn a_reading_is_the_whole_pulls_or_fetching(
        acts in store(),
        held in prop::collection::vec(any::<bool>(), 1..8),
    ) {
        let objects = objects(&acts);
        let (skeleton, everything) = device(&objects, &[true]);
        let landed = skeleton.landed();
        let Standing::Whole(whole) = standing(&landed, &everything) else {
            return Err(TestCaseError::fail("a device holding every literal waits for none"));
        };
        let whole_reading = priced(&whole);
        let (skeleton, prints) = device(&objects, &held);
        let landed = skeleton.landed();
        let held_names: BTreeSet<&Hash> = prints.names().collect();
        match standing(&landed, &prints) {
            Standing::Whole(read) => {
                prop_assert_eq!(&read, &whole);
                prop_assert_eq!(priced(&read), whole_reading);
            }
            Standing::Fetching(lacking) => {
                let waits: BTreeSet<&Hash> = lacking.iter().map(|n| n.name()).collect();
                let unheld: BTreeSet<&Hash> = whole
                    .iter()
                    .map(|(name, _)| *name)
                    .filter(|name| !held_names.contains(name))
                    .collect();
                prop_assert!(!waits.is_empty());
                prop_assert_eq!(&waits, &unheld);
                let (first, rest) = lacking_first(&landed, &prints);
                let ordered: Vec<&Hash> = first.iter().chain(&rest).map(|n| n.name()).collect();
                prop_assert_eq!(ordered.len(), waits.len());
                prop_assert_eq!(ordered.into_iter().collect::<BTreeSet<_>>(), waits);
            }
        }
    }
}
