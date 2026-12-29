//! The Inbox of a page of the shared state, over the box's real server: what a page hears, and what the box takes.

use prodrome_dag::sign::Secret;
use prodrome_data::literal::Datetime;
use suzatary_cli::commands::tap::{LETTERS, Page};
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::tap_answer::TapAnswer;
use suzatary_taps::{Asks, Stand, Tap};
use viewtree::state::Said;

use crate::common;
use crate::init::tree;
use common::FakeModel;
use common::scene::{Live, World};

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
            r#"{"say": "Here is the second.",
            "calls": [{"verb": "propose_email", "args": {
              "account": "her@example.invalid",
              "to": "clerk@example.test",
              "subject": "The survey",
              "body": "Sending the survey today.",
              "why": "The clerk asked for it.",
              "sources": "mail:a1b2c3d4e5f6"
            }}]}"#,
            r#"{"say": "Proposed."}"#,
        ]))
        .start();
    files(&live, "The deed");
    live
}

/// One more card, of a conversation of its own.
fn files(live: &Live, topic: &str) {
    let _asked = common::exchange(&live.base, topic, "write the mail");
}

/// The page of ada's phone, begun with what the box tells a page that has nothing.
fn opens(live: &Live, signer: &Secret) -> Page {
    common::inbox_page(&live.base, "ada", signer)
}

/// One post, and the text of its answer.
fn posts(live: &Live, page: &mut Page) -> String {
    let letter = page.letter().expect("a letter");
    let answer = live.post("a page asks", LETTERS, &letter).expect(200, &[]);
    let text = answer.body.to_string();
    page.hears(serde_json::from_value(answer.body).expect("a letter"))
        .expect("the page hears it");
    text
}

fn stands(page: &Page) -> Vec<(String, Stand)> {
    page.stands().expect("reads").into_iter().collect()
}

fn taps(page: &mut Page, card: &str, over: &[String], signer: &Secret) {
    let tap = Tap {
        proposal: ProposalId::new(card).expect("an id"),
        answer: TapAnswer::Dismiss {
            reason: "not now".to_owned(),
        },
    };
    let at = Datetime::new(2026, 12, 1, 9, 0, 0, 0).expect("an instant");
    page.taps(&tap, at, over, signer).expect("the page taps");
}

#[test]
fn a_page_hears_the_inbox_and_the_box_takes_its_tap_once() {
    let live = filed("letters-tap");
    let phone = common::phone();
    let mut page = opens(&live, &phone);
    let mut other = opens(&live, &phone);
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

    let over = stands(&page)[0].1.said.clone();
    taps(&mut page, &card, &over, &phone);
    assert_eq!(stands(&page)[0].1.asks, Asks::Tapped);
    let again = page.letter().expect("a letter");
    posts(&live, &mut page);
    assert_eq!(page.told().expect("reads"), [Said::Has]);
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
    let mut page = opens(&live, &phone);
    let over = stands(&page)[0].1.said.clone();
    taps(&mut page, "nobody", &over, &phone);
    posts(&live, &mut page);
    let [Said::Refused { words }] = &page.told().expect("reads")[..] else {
        panic!("the box says no: {:?}", page.told().expect("reads"));
    };
    assert!(!words.is_empty());
}

#[test]
fn a_tap_of_an_unknown_device_is_not_taken() {
    let live = filed("letters-stranger");
    let stranger = suzatary_connect::cast::keys::secret(&"9".repeat(64));
    let mut page = opens(&live, &stranger);
    let card = stands(&page)[0].0.clone();
    let over = stands(&page)[0].1.said.clone();
    taps(&mut page, &card, &over, &stranger);
    files(&live, "The survey");
    let letter = page.letter().expect("a letter");
    let answer = live
        .post("a stranger taps", LETTERS, &letter)
        .expect(202, &[]);
    page.hears(serde_json::from_value(answer.body).expect("a letter"))
        .expect("the page hears it");
    assert_eq!(page.told().expect("reads"), [Said::NotYet]);
    assert_eq!(stands(&page).len(), 2, "the stranger hears of a new card");
    let of_card = stands(&page).into_iter().find(|(id, _)| *id == card);
    assert_eq!(
        of_card.expect("the card").1.asks,
        Asks::Tapped,
        "the phone keeps its answer"
    );
    let held = live.get("the box", LETTERS).expect(200, &[]).body;
    assert!(!held.to_string().contains("not now"));
}

#[test]
fn a_box_put_back_from_an_older_copy_hears_from_a_page_what_it_lost() {
    let live = filed("letters-restored");
    let store = live.fakes.root.join("inbox");
    let older = tree(&store);

    let (survey, _asked) = common::exchange(&live.base, "The survey", "write to the clerk");
    let tapped = common::act_card(
        &format!(
            "{}/api/secretary/conversations/{survey}/proposals/0/dismiss",
            live.base
        ),
        &serde_json::json!({ "reason": "not now" }),
    );
    assert_eq!(common::status(&tapped), 200, "the box answers the tap");
    let mut page = opens(&live, &common::phone());
    let whole = stands(&page);

    for lost in tree(&store)
        .keys()
        .filter(|path| !older.contains_key(*path))
    {
        std::fs::remove_file(lost).expect("the file goes");
    }
    for (path, bytes) in &older {
        std::fs::write(path, bytes).expect("the file of the copy");
    }
    let fresh = |live: &Live| stands(&opens(live, &common::phone()));
    assert_eq!(fresh(&live).len(), 1, "the box is as it was");

    posts(&live, &mut page);
    posts(&live, &mut page);
    assert_eq!(
        fresh(&live),
        whole,
        "the card, its tap and the answer are back"
    );
}
