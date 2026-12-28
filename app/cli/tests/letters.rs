//! The Inbox of a page of the shared state, over the box's real server: what a page hears, and what the box takes.

use std::collections::BTreeSet;

use prodrome_dag::sign::Secret;
use prosopon::kept::Device;
use prosopon_store::proof::{Keys, Signed, Writer};
use prosopon_store::run::Run;
use prosopon_store::server::{Gives, Says, Server, Stored, server};
use prosopon_store::shelf::{Folded as _, Shelf};
use serde_json::Value;
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::inbox_event::InboxVocabulary;
use suzatary_inbox::secretary::tap_answer::TapAnswer;
use suzatary_taps::{Asks, Stand, Tap, Taps};
use viewtree::replica::{Holds, Needs, Over, Store as _};
use viewtree::state::Said;

use crate::common;
use common::FakeModel;
use common::scene::{Live, World};

const LETTERS: &str = "/api/stores/inbox/letters";

type Page = Shelf<Taps, Signed, Server>;

fn filed(tag: &str) -> Live {
    let live = World::ada(tag)
        .model(FakeModel::saying([
            r#"{"say": "Here is the reply.",
            "calls": [{"verb": "propose_email", "args": {
              "account": "her@example.invalid",
              "to": "counsel@example.test",
              "subject": "The deed",
              "body": "Sending the deed today.",
              "why": "Counsel asked for it.",
              "sources": "mail:a1b2c3d4e5f6"
            }}]}"#,
            r#"{"say": "Proposed."}"#,
        ]))
        .start();
    common::exchange(&live.base, "The deed", "write to counsel");
    live
}

/// The page of ada's phone, begun with what the box tells a page that has nothing.
fn opens(live: &Live, run: u8, signer: &Secret) -> Page {
    let opening = live.get("a page opens", LETTERS).expect(200, &[]).body;
    let writer = Writer {
        run: Run::from([run; 32]),
        actor: common::actor("ada"),
        key: Keys {
            key: signer.public(),
            // A phone reads its own answers before the box knows it.
            root: signer.public(),
            roots: BTreeSet::from([common::cast_keys().root().public()]),
        },
        epoch: 0,
    };
    let opening: Stored = serde_json::from_value(opening).expect("a letter");
    let none = Device::Clearable { things: Vec::new() };
    Page::open(&InboxVocabulary, writer, &opening, &none).expect("the page opens")
}

fn letter(page: &Page) -> Value {
    let letters = page.letters().expect("letters");
    let Some(Gives::Server(posted)) = letters.get(&server()) else {
        panic!("the page has a letter for the box");
    };
    serde_json::json!({
        "letter": posted,
        "needs": Needs { readings: vec!["taps".to_owned()], holds: Holds::Everything },
    })
}

/// One post, and the text of its answer.
fn posts(live: &Live, page: &mut Page) -> String {
    let body = letter(page);
    let answer = live
        .post("a page asks", LETTERS, &body)
        .expect(200, &[])
        .body;
    let text = answer.to_string();
    let answer: Stored = serde_json::from_value(answer).expect("a letter");
    page.join(&server(), &Says::Server(answer))
        .expect("the page hears it");
    text
}

fn stands(page: &Page) -> Vec<(String, Stand)> {
    Taps::read(&page.read())
        .expect("reads")
        .into_iter()
        .collect()
}

fn taps(page: &mut Page, card: &str, second: u32, signer: &Secret) {
    let tap = Tap {
        proposal: ProposalId::new(card).expect("an id"),
        answer: TapAnswer::Dismiss {
            reason: "not now".to_owned(),
        },
    };
    let saw = page.heads().expect("heads");
    page.seal(
        &tap,
        1_796_115_600_000 + u64::from(second),
        Over::Screen(&saw),
    )
    .expect("seals");
    page.sign(signer).expect("signs");
}

fn said(page: &Page) -> Vec<Said> {
    let own = page.own().expect("own");
    own.into_iter()
        .flat_map(|own| own.standing.others.into_values())
        .collect()
}

#[test]
fn a_page_hears_the_inbox_and_the_box_takes_its_tap_once() {
    let live = filed("letters-tap");
    let phone = common::phone();
    let mut page = opens(&live, 1, &phone);
    let mut other = opens(&live, 2, &phone);
    let [
        (
            card,
            Stand {
                asks: Asks::Open, ..
            },
        ),
    ] = &stands(&page)[..]
    else {
        panic!("one card waits: {:?}", stands(&page));
    };
    let card = card.clone();

    taps(&mut page, &card, 0, &phone);
    assert_eq!(stands(&page)[0].1.asks, Asks::Tapped);
    let again = letter(&page);
    posts(&live, &mut page);
    assert_eq!(said(&page), [Said::Has]);
    live.post("the same letter again", LETTERS, &again)
        .expect(200, &[]);
    let held = live.get("the box", LETTERS).expect(200, &[]).body;
    assert_eq!(held.to_string().matches("TappedDismiss(").count(), 1);

    let change = posts(&live, &mut other);
    assert!(
        !change.contains("Sending the deed today."),
        "a page hears a card once"
    );
    assert_ne!(stands(&other)[0].1.asks, Asks::Open);
}

#[test]
fn a_tap_that_the_box_refuses_comes_back_with_its_words() {
    let live = filed("letters-refused");
    let phone = common::phone();
    let mut page = opens(&live, 1, &phone);
    taps(&mut page, "nobody", 0, &phone);
    posts(&live, &mut page);
    let [Said::Refused { words }] = &said(&page)[..] else {
        panic!("the box says no: {:?}", said(&page));
    };
    assert!(!words.is_empty());
}

#[test]
fn a_tap_of_an_unknown_device_is_not_taken() {
    let live = filed("letters-stranger");
    let stranger = suzatary_connect::cast::keys::secret(&"9".repeat(64));
    let mut page = opens(&live, 1, &stranger);
    let card = stands(&page)[0].0.clone();
    taps(&mut page, &card, 0, &stranger);
    live.post("a stranger taps", LETTERS, &letter(&page))
        .expect(403, &[]);
    assert_eq!(
        stands(&page)[0].1.asks,
        Asks::Tapped,
        "the phone keeps its answer"
    );
    let own = page.own().expect("own");
    assert_eq!(own.len(), 1, "the phone knows what it answered");
    let held = live.get("the box", LETTERS).expect(200, &[]).body;
    assert!(!held.to_string().contains("not now"));
}
