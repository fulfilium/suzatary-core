//! `store::memoised`'s laws. They hold their store in [`suzatary_stores::stores::InMemory`], which reads
//! its hold from `stores::Store`, above the store's cut.

use std::cell::Cell;
use std::sync::Mutex;

use prodrome_memo::{Cache, Lru};
use prodrome_todo::event::mk_created;

use suzatary_record::record::{ChainEvent, TodoEvent, chain_vocabulary, stored};
use suzatary_store::store::Reads as _;
use suzatary_store::store::{Prodrome, StoreError};
use suzatary_store::store::{Version, memoised};
use suzatary_stores::stores::InMemory;

fn created(todo: &str) -> TodoEvent {
    mk_created(
        todo,
        prodrome_data::literal::Datetime::new(2026, 10, 13, 9, 0, 0, 0).expect("an instant"),
        "ada",
        "A todo",
        "",
    )
    .expect("valid")
}

// A count of the objects, read through the cache or straight: the cache never answers what a
// read of the store now would not.
#[test]
fn a_held_reading_is_the_stores_reading_now_and_read_once_per_heads() {
    let store: InMemory<ChainEvent> = InMemory::<ChainEvent>::at(chain_vocabulary());
    let cache = Mutex::new(Cache::new(Lru::new(4)));
    let reads = Cell::new(0);
    let counted = |s: &InMemory<ChainEvent>| {
        reads.set(reads.get() + 1);
        s.objects().map(|objects| objects.len())
    };
    for (i, todo) in ["one", "two", "three"].into_iter().enumerate() {
        store.append(stored(created(todo))).expect("appends");
        for _ in 0..3 {
            let version = Version::new().store("todos", &store).expect("heads");
            let held = memoised(&cache, b"count", &version, || counted(&store)).expect("reads");
            assert_eq!(held, store.objects().expect("reads").len());
        }
        assert_eq!(reads.get(), i + 1, "read once while the heads stood");
    }
}

#[test]
fn two_functions_over_one_store_are_two_entries_and_a_refusal_holds_nothing() {
    let store: InMemory<ChainEvent> = InMemory::<ChainEvent>::at(chain_vocabulary());
    store.append(stored(created("one"))).expect("appends");
    let cache = Mutex::new(Cache::new(Lru::new(4)));
    let version = Version::new().store("todos", &store).expect("heads");
    assert!(
        memoised(&cache, b"seven", &version, || Err(StoreError::unreadable(
            "memory", "refused"
        )))
        .is_err()
    );
    assert_eq!(
        memoised(&cache, b"seven", &version, || Ok(7)).expect("reads"),
        7
    );
    assert_eq!(
        memoised(&cache, b"eight", &version, || Ok(8)).expect("reads"),
        8
    );
    assert_eq!(
        memoised(&cache, b"seven", &version, || Ok(0)).expect("reads"),
        7
    );
}

/// A write to a store the version names moves its key, a write to another store does not, and
/// the argument is part of the key.
#[test]
fn a_write_moves_the_key_exactly_when_the_version_names_the_store() {
    use proptest::prelude::*;
    proptest!(|(script in proptest::collection::vec(0usize..3, 1..12))| {
        let stores: [InMemory<ChainEvent>; 3] =
            std::array::from_fn(|_| InMemory::<ChainEvent>::at(chain_vocabulary()));
        let key = |stores: &[InMemory<ChainEvent>; 3]| {
            Version::new()
                .store("a", &stores[0])
                .and_then(|v| v.store("b", &stores[1]))
                .expect("heads")
        };
        for (n, written) in script.into_iter().enumerate() {
            let before = key(&stores);
            stores[written].append(stored(created(&format!("todo{n}")))).expect("appends");
            prop_assert_eq!(key(&stores) != before, written < 2, "store {} written", written);
        }
        let held = Version::new().store("a", &stores[0]).expect("heads");
        let cache = Mutex::new(Cache::new(Lru::new(4)));
        prop_assert_eq!(memoised(&cache, b"f", &held, || Ok(1)).expect("reads"), 1);
        let given = held.given(b"x");
        prop_assert_eq!(memoised(&cache, b"f", &given, || Ok(2)).expect("reads"), 2);
    });
}
