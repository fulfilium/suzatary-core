//! The law of door 1's names, a privacy boundary: over the stores a deployment holds, of each
//! `Kept`, and over the names a write holds, a write to a public store is refused exactly when
//! one name is a store by a chain's name or a todo by the genesis of a private store, whether the
//! name stands in a text or as a `RefIn` of a term.

use prodrome_data::event::{Hash, TodoId};
use prodrome_data::literal::Datetime;
use prodrome_fpl::fpl;
use prodrome_todo::group::{ALL_OF, Edge, Group, Referent};
use proptest::prelude::*;
use suzatary_base::chains::ChainName;
use suzatary_cli::commands::door::{Home, judged, names_in};
use suzatary_plan::wait::Kept;
use suzatary_record::record::{MarkupSource, TodoEvent, mk_authored};

/// How a write names the todo of a store.
#[derive(Debug, Clone)]
enum Name {
    /// `todo:<chain>/<id>`, in a text.
    ChainInText(usize),
    /// `todo:+<the first `len` hex of the genesis>/<id>`, in a text.
    GenesisInText(usize, usize),
    /// `RefIn(<chain>, <id>)`.
    ChainInTerm(usize),
    /// `RefIn(<whole genesis>, <id>)`.
    WholeInTerm(usize),
    /// `RefIn(<the first `len` hex of the genesis>, <id>)`: a name, for it is no whole genesis.
    PrefixInTerm(usize, usize),
    /// A genesis that no store held begins, in a text and in a term.
    Unheld(String),
}

fn names(held: usize) -> impl Strategy<Value = Name> {
    prop_oneof![
        (0..held).prop_map(Name::ChainInText),
        (0..held, 8usize..=64).prop_map(|(store, len)| Name::GenesisInText(store, len)),
        (0..held).prop_map(Name::ChainInTerm),
        (0..held).prop_map(Name::WholeInTerm),
        (0..held, 8usize..64).prop_map(|(store, len)| Name::PrefixInTerm(store, len)),
        "[0-9a-f]{64}".prop_map(Name::Unheld),
    ]
}

fn kept() -> impl Strategy<Value = Kept> {
    prop_oneof![
        Just(Kept::Private),
        Just(Kept::Public),
        Just(Kept::Followed)
    ]
}

/// The stores held, each by a name and a genesis, and the names of a write.
fn deployment() -> impl Strategy<Value = (Vec<(Kept, String)>, Vec<Name>)> {
    proptest::collection::vec((kept(), "[0-9a-f]{64}"), 1..=4).prop_flat_map(|stores| {
        let held = stores.len();
        (Just(stores), proptest::collection::vec(names(held), 0..=5))
    })
}

fn at() -> Datetime {
    Datetime::new(2026, 12, 1, 12, 0, 0, 0).expect("a real instant")
}

/// A write whose text says the names that stand in a text and whose term holds the others.
fn write(stores: &[(Kept, String)], said: &[Name]) -> TodoEvent {
    let mut texts = Vec::new();
    let mut edges = Vec::new();
    for (n, name) in said.iter().enumerate() {
        let id = TodoId::new(format!("m{n}")).expect("an id");
        let genesis = |store: &usize| stores[*store].1.as_str();
        let (text, store) = match name {
            Name::ChainInText(store) => (Some(format!("todo:s{store}/{id}")), None),
            Name::GenesisInText(store, len) => (
                Some(format!("todo:+{}/{id}", &genesis(store)[..*len])),
                None,
            ),
            Name::ChainInTerm(store) => (None, Some(format!("s{store}"))),
            Name::WholeInTerm(store) => (None, Some(genesis(store).to_owned())),
            Name::PrefixInTerm(store, len) => (None, Some(genesis(store)[..*len].to_owned())),
            Name::Unheld(unheld) => (Some(format!("todo:+{unheld}/{id}")), Some(unheld.clone())),
        };
        texts.extend(text);
        edges.extend(store.map(|store| Edge {
            member: Referent::In {
                store: TodoId::new(store).expect("a store"),
                todo: id,
            },
            weight: 1.0,
            offset: 0.0,
        }));
    }
    let spec = if edges.is_empty() {
        fpl::mk_flat(1.0).expect("a flat")
    } else {
        Group::new(ALL_OF, edges).expect("a group").term().clone()
    };
    mk_authored(
        "zzwrite",
        at(),
        "ada",
        "todo",
        at(),
        MarkupSource::escaped("Write"),
        spec,
        texts,
        "",
        MarkupSource::empty(),
        None,
        vec![],
        vec![],
        "",
    )
    .expect("a record")
}

/// Whether a public store may not hold `name`, said without the door: a chain's name is no word
/// of the store's readers, and a private store's genesis is no word of a public store.
fn forbidden(name: &Name, stores: &[(Kept, String)]) -> bool {
    let private = |store: &usize| stores[*store].0 == Kept::Private;
    match name {
        Name::ChainInText(_) | Name::ChainInTerm(_) | Name::PrefixInTerm(..) => true,
        Name::GenesisInText(store, _) | Name::WholeInTerm(store) => private(store),
        Name::Unheld(_) => false,
    }
}

proptest! {
    #[test]
    fn door_1_refuses_a_name_of_a_chain_or_of_a_private_genesis(
        (stores, said) in deployment()
    ) {
        let geneses: Vec<&str> = stores.iter().map(|(_, genesis)| &genesis[..8]).collect();
        let unheld: Vec<&str> = said
            .iter()
            .filter_map(|name| match name {
                Name::Unheld(genesis) => Some(&genesis[..8]),
                _ => None,
            })
            .collect();
        let distinct: std::collections::BTreeSet<&str> =
            geneses.iter().chain(&unheld).copied().collect();
        prop_assume!(distinct.len() == geneses.len() + unheld.len());
        let held = Ok(stores
            .iter()
            .enumerate()
            .map(|(i, (kept, genesis))| {
                (
                    ChainName::new(format!("s{i}")).expect("a name"),
                    Home::Begun(Hash::new(genesis.clone()).expect("hex")),
                    *kept,
                )
            })
            .collect());
        let refused = judged(&held, &names_in(&write(&stores, &said))).is_err();
        prop_assert_eq!(refused, said.iter().any(|name| forbidden(name, &stores)));
    }
}
