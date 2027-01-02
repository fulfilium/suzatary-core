//! What a page draws of its own tap before the box has heard it ([`Taps`]).

use prodrome_data::event::{Envelope, Hash, seal_hash};
use proptest::prelude::*;
use proptest::sample::subsequence;
use prosopon::kept::{Device, Given, Thing};
use prosopon_store::server::{Gives, server};
use prosopon_store::shelf::Folded;
use suzatary_inbox::drawn::{a_response, asked};
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::inbox::{Asked, ProposalId};
use suzatary_inbox::secretary::inbox_event::{InboxEvent, Said};
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_inbox::secretary::tap_answer::TapAnswer;
use suzatary_taps::drawn::{at, change, office, opened};
use suzatary_taps::opening::{self, Begun, Held, Opening, Read};
use suzatary_taps::{Tap, Taps};
use viewtree::replica::{Heads, Needs, Over, Store};
use viewtree::state::{Holder, Part, Wait};

/// The restoring of a withdrawn card, which sends nothing.
fn restores(card: usize) -> Asked {
    let card = format!("proposal:default/{card}").parse().expect("a ref");
    Asked {
        proposal: Proposal::Act(Act::Restore { card }),
        ..asked()
    }
}

/// An email, and an act that sends nothing.
fn cards() -> [(ProposalId, Asked); 2] {
    [asked(), restores(1)].map(|asked| (ProposalId::of(&asked, at(0)), asked))
}

fn asking() -> [(ProposalId, Envelope<InboxEvent>); 2] {
    cards().map(|(card, asked)| {
        let said = Said::Asked(Box::new(asked));
        let asking = change(Vec::new(), "assistant", &card, 0, said);
        (card, asking)
    })
}

fn perform() -> TapAnswer {
    TapAnswer::Perform {
        note: String::new(),
        always: false,
    }
}

fn dismiss() -> TapAnswer {
    TapAnswer::Dismiss {
        reason: "not now".to_owned(),
    }
}

/// One write of a drawn history: on which card, over which of the writes before it, saying what.
fn a_write() -> impl Strategy<Value = (usize, Vec<usize>, Said)> {
    let said = prop_oneof![
        3 => prop_oneof![Just(perform()), Just(dismiss())].prop_map(Said::Tapped),
        3 => a_response().prop_map(Said::Responded),
        1 => Just(Said::Removed),
    ];
    let over = subsequence((0..8).collect::<Vec<_>>(), 0..4);
    (0_usize..2, over, said)
}

/// A history of both cards, each write over the asking and the drawn ones of its card before it.
fn history(writes: Vec<(usize, Vec<usize>, Said)>) -> [Vec<Envelope<InboxEvent>>; 2] {
    let mut held = asking().map(|(_, asking)| vec![asking]);
    for (second, (card, over, said)) in (1..).zip(writes) {
        let next = resting(&held, card, &over, second, said);
        held[card].push(next);
    }
    held
}

fn resting(
    held: &[Vec<Envelope<InboxEvent>>; 2],
    card: usize,
    over: &[usize],
    second: u32,
    said: Said,
) -> Envelope<InboxEvent> {
    let before = &held[card];
    let over = over.iter().filter_map(|n| before.get(*n));
    let deps = std::iter::once(&before[0]).chain(over);
    let deps: std::collections::BTreeSet<Hash> = deps.map(seal_hash).collect();
    let by = match said {
        Said::Tapped(_) => "device0",
        Said::Asked(_) | Said::Responded(_) | Said::Removed => "assistant",
    };
    change(
        deps.into_iter().collect(),
        by,
        &cards()[card].0,
        second,
        said,
    )
}

/// What the device of a person keeps where the box tells [`many`] cards, and the person dismissed the first card and still
/// can undo the dismissal of the second one.
fn kept() -> Vec<Thing> {
    let mut page = opens(&told(), Vec::new());
    let many = many();
    let on = |asking: &Envelope<InboxEvent>| {
        let over = Heads::from([("inbox".to_owned(), vec![seal_hash(asking).to_string()])]);
        let proposal = asking.event().expect("an event").proposal.clone();
        let answer = dismiss();
        let tap = Tap { proposal, answer };
        (tap, over)
    };
    let wait = Wait {
        words: "Dismissed".to_owned(),
        ms: 5000,
    };
    let (first, over) = on(&many[0]);
    page.seal(&first, 1, Over::Named(&over)).expect("seals");
    let (second, over) = on(&many[1]);
    page.hold(&[second], 2, Over::Named(&over), &wait)
        .expect("holds");
    let roots = given(&page).into_iter().filter_map(|given| match given {
        Given::Root(root) => Some(root),
        Given::Unsigned(_) | Given::Replace { .. } => None,
    });
    roots
        .flat_map(|root| std::iter::once(root.thing).chain(root.rests))
        .collect()
}

/// What `page` has for its device to keep and to sign.
fn given(page: &Held) -> Vec<Given> {
    match page.letters().expect("letters").remove(&Holder::Device) {
        Some(Gives::Device(given)) => given,
        Some(Gives::Server(_)) | None => panic!("the device is given nothing"),
    }
}

fn opens(store: &serde_json::Value, things: Vec<Thing>) -> Held {
    let opening = opened(store, things).to_string();
    prodrome_json::from_str::<Opening>(&opening)
        .expect("opens")
        .into()
}

/// As [`opens`], a slice at a time.
fn reads(store: &serde_json::Value, things: Vec<Thing>) -> Held {
    let opening = opened(store, things).to_string();
    let mut begun = prodrome_json::from_str::<Begun>(&opening).expect("begins");
    loop {
        match begun.more().expect("reads") {
            Read::Part(rest) => begun = rest,
            Read::Whole(_, held) => return held,
        }
    }
}

fn told() -> serde_json::Value {
    let told = office(many())
        .frame(&Needs::everything())
        .expect("the box tells its Inbox");
    serde_json::to_value(told).expect("a print")
}

/// Fifty cards, and what the same person answered to all but the first two on another device, which signed it.
fn many() -> Vec<Envelope<InboxEvent>> {
    let cards = (1..=50).map(restores);
    let cards: Vec<_> = cards
        .map(|asked| (ProposalId::of(&asked, at(0)), asked))
        .collect();
    let asking = cards.iter().map(|(card, asked)| {
        let said = Said::Asked(Box::new(asked.clone()));
        change(Vec::new(), "assistant", card, 0, said)
    });
    let asking: Vec<_> = asking.collect();
    let answers = cards.iter().zip(&asking).skip(2).map(|((card, _), asked)| {
        let said = Said::Tapped(dismiss());
        change(vec![seal_hash(asked)], "device0", card, 1, said)
    });
    let answers: Vec<_> = answers.collect();
    [asking, answers].concat()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]

    /// A page reads what the device kept and the box told a slice at a time, and it opens on the Inbox that is opened
    /// whole, whichever object comes first.
    #[test]
    fn a_page_reads_in_slices_what_opens_whole(
        (things, shuffled) in Just(kept()).prop_flat_map(|things| {
            (Just(things.clone()), Just(things).prop_shuffle())
        }),
        tells in any::<bool>(),
    ) {
        let device = Device::Lasting { things: things.clone() };
        let store = opening::kept(&device).expect("the genesis is kept");
        let store = serde_json::to_value(store).expect("a print");
        let whole = opens(&store, things);
        let slices = reads(&if tells { told() } else { store }, shuffled);
        prop_assert_eq!(whole.waits().len(), 1);
        prop_assert_eq!(whole.waits(), slices.waits());
        prop_assert_eq!(whole.own(), slices.own());
        prop_assert_eq!(given(&whole), given(&slices));
        let [whole, slices] = [whole, slices].map(|held| Taps::read(&held.read()).expect("reads"));
        prop_assert_eq!(whole.len(), 50);
        prop_assert_eq!(whole, slices);
    }
}

/// A device that has heard the whole Inbox opens it without the box, and then sends the box nothing of it.
#[test]
fn a_device_that_has_the_inbox_sends_none_of_it_back() {
    let heard = opens(&told(), Vec::new());
    let things: Vec<_> = given(&heard)
        .into_iter()
        .filter_map(|given| match given {
            Given::Root(root) => Some(root),
            Given::Unsigned(_) | Given::Replace { .. } => None,
        })
        .flat_map(|root| std::iter::once(root.thing).chain(root.rests))
        .collect();
    let device = Device::Lasting {
        things: things.clone(),
    };
    let store = serde_json::to_value(opening::kept(&device)).expect("a print");
    let again = opens(&store, things);
    let sent = match again.letters().expect("letters").remove(&server()) {
        Some(Gives::Server(posted)) => posted.0.prints.len(),
        Some(Gives::Device(_)) => panic!("the box is told nothing of a device"),
        None => 0,
    };
    assert_eq!(sent, 0);
}

proptest! {
    /// What a page draws of its own tap before the box has it is what the box's history reads once it
    /// has, where the tap rests on all that is said of the card.
    #[test]
    fn a_tap_drawn_early_is_the_tap_read(
        writes in prop::collection::vec(a_write(), 0..8),
        card in 0_usize..2,
        answer in prop_oneof![Just(perform()), Just(dismiss())],
    ) {
        let held = history(writes);
        let tap = resting(&held, card, &(0..9).collect::<Vec<_>>(), 30, Said::Tapped(answer.clone()));
        let mut early = office(held.concat()).read::<Taps>().expect("reads");
        Taps::apply(&mut early, &Tap { proposal: cards()[card].0.clone(), answer });
        let after = [held.concat(), vec![tap]].concat();
        prop_assert_eq!(early, office(after).read::<Taps>().expect("reads"));
    }
}
