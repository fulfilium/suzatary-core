//! A tap on a device whose inbox holds a card the box stored in an older form: the tab writes it
//! and the box takes it. The tab's write reads every object it holds and prints it again, so one
//! card that does not print as it was stored stops every tap of that store.

use prodrome_dag::dag::Dag;
use prodrome_data::event::{Actor, Envelope, Hash, canonical, canonical_envelope, parse_envelope};
use prodrome_data::literal::Datetime;
use suzatary_connect::cast::keys;
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::inbox_event::{InboxEvent, InboxVocabulary, Said};
use suzatary_inbox::secretary::inbox_rule::InboxRule;
use suzatary_inbox::secretary::tap_answer::TapAnswer;

use super::*;

/// A card filed before a todo's price became a cycle, as the box stored it.
const ASKED: &str = "Asked(proposal='p0', at=datetime(2026, 10, 12, 9, 0, 0), actor='assistant', \
    act=Changes(chain='life', acts=(Add(todo='lease', body='Renew the *lease*', \
    rationale='it lapses', kind='todo', category='home', priority=FlatPrice(percent=40), \
    detail='', waiting_on=''),)), why='she asked', sources=('mail:abcdef012345',), \
    asked='proposal:default/0', serves=None, spec=None)";

#[test]
fn a_tap_lands_beside_a_card_stored_in_an_older_form() {
    let vocabulary = InboxVocabulary;
    let genesis = format!("Genesis(label='inbox', nonce='{}')", "0".repeat(32));
    let begun = Hash::of_bytes(genesis.as_bytes());
    let asked = format!(
        "Change(genesis='{}', deps=(), event={ASKED})",
        begun.to_hex()
    );
    let box_holds: Dag<InboxEvent> = [&genesis, &asked]
        .into_iter()
        .map(|print| {
            let object = parse_envelope::<InboxEvent>(&vocabulary, print).expect("an object");
            (Hash::of_bytes(print.as_bytes()), object)
        })
        .collect();

    let mut tab = Store::<InboxEvent>::default();
    tab.replica.write(
        [genesis, asked]
            .into_iter()
            .map(|print| Object::read::<InboxEvent>(&vocabulary, print))
            .collect(),
    );
    let tap = canonical(&InboxEvent {
        proposal: ProposalId::new("p0").expect("a card"),
        at: Datetime::new(2026, 12, 1, 9, 0, 5, 0).expect("an instant"),
        actor: Actor::new("device0").expect("an actor"),
        said: Said::Tapped(TapAnswer::Perform {
            note: String::new(),
            always: false,
        }),
    });
    // What `Store::append` runs, short of the error a page is thrown.
    let mut reading = tab.fresh().expect("the tab reads its store");
    let appended: serde_json::Value = serde_json::from_str(
        &prodrome_wasm_exports::append(&mut reading, &tap, None).expect("the tab writes the tap"),
    )
    .expect("JSON");
    let [change] = appended["objects"].as_array().expect("objects").as_slice() else {
        panic!("one change: {appended}");
    };
    let name = Hash::new(change["hash"].as_str().expect("a name")).expect("a name");
    let signed: Envelope<InboxEvent> = Envelope::Signed(keys::secret(keys::PHONE).sign(&name));
    let posted = [
        change["text"].as_str().expect("a print").to_owned(),
        canonical_envelope(&signed),
    ];

    let chain = suzatary_stores::stores::phone_trusted(&["device0"]);
    let trusting = suzatary_signatures::signatures::Trusting::held(
        &suzatary_signatures::signatures::Keeping::stores(&[&chain]),
        &keys::root(),
    )
    .expect("reads");
    let received = suzatary_api::sync::receive_changes::<InboxRule>(
        suzatary_api::sync::Holding {
            history: &box_holds,
            world: &keys::root(),
        },
        &posted,
        &(),
        &Actor::new("device0").expect("an actor"),
        &trusting,
    );
    assert!(
        received
            .outcome
            .taken
            .iter()
            .any(|(taken, _)| *taken == name),
        "{:?}",
        received.outcome.refused
    );
}
