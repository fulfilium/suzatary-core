//! `store::signing`'s laws. They hold their store in [`suzatary_stores::stores::InMemory`], which reads
//! its hold from `stores::Store`, above the store's cut.

use prodrome_data::literal::Datetime;
use prodrome_todo::event::mk_completed;

use suzatary_record::record::{ChainEvent, TodoEvent, chain_vocabulary, stored};
use suzatary_store::store::*;
use suzatary_stores::stores::InMemory;

fn done(todo: &str) -> TodoEvent {
    let at = Datetime::new(2026, 10, 5, 9, 0, 0, 0).expect("an instant");
    mk_completed(todo, at, "ada", "").expect("an event")
}

/// A signer that cannot sign refuses with its reason and appends nothing.
#[test]
fn a_missing_key_refuses_and_writes_nothing() {
    let store = Signing::new(
        InMemory::<ChainEvent>::at(chain_vocabulary()),
        Signer::Refusing("SUZATARY_BOX_KEY does not resolve".to_owned()),
    );
    let refused = store.append(stored(done("alpha"))).expect_err("refused");
    assert!(
        refused
            .to_string()
            .contains("SUZATARY_BOX_KEY does not resolve")
    );
    assert!(store.objects().expect("reads").is_empty());
}
