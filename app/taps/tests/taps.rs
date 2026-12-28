//! What the box says of a tap ([`Door`]), and what a page draws before it has heard ([`Taps`]).

use std::collections::BTreeMap;

use prodrome_data::change::mk_change;
use prodrome_data::event::{Actor, Envelope, Hash, canonical_envelope, seal_hash};
use prodrome_data::genesis::{Genesis, mk_genesis};
use prodrome_data::literal::Datetime;
use proptest::prelude::*;
use proptest::sample::subsequence;
use prosopon_store::office::{Office, Record, Verdict};
use prosopon_store::proof::{Keys, Signed, Writer, added, signed_by};
use prosopon_store::run::Run;
use suzatary_connect::cast::keys;
use suzatary_inbox::drawn::{a_response, asked};
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::inbox::{Asked, ProposalId};
use suzatary_inbox::secretary::inbox_event::{InboxEvent, InboxVocabulary, Said};
use suzatary_inbox::secretary::inbox_rule::{NOT_HELD, ONLY_THE_BOX_ASKS};
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_inbox::secretary::sending::OPERATOR_MAY_NOT_SEND;
use suzatary_inbox::secretary::tap_answer::TapAnswer;
use suzatary_taps::{Door, Tap, Taps};
use viewtree::state::Part;

fn at(second: u32) -> Datetime {
    Datetime::new(2026, 12, 1, 9, 0, second, 0).expect("an instant")
}

fn actor(name: &str) -> Actor {
    Actor::new(name).expect("an actor")
}

fn genesis() -> Genesis {
    mk_genesis("inbox", &"0".repeat(32)).expect("a genesis")
}

/// An email, and the restoring of a withdrawn card, which sends nothing.
fn cards() -> [(ProposalId, Asked); 2] {
    let restores = Asked {
        proposal: Proposal::Act(Act::Restore {
            card: "proposal:default/1".parse().expect("a ref"),
        }),
        ..asked()
    };
    [asked(), restores].map(|asked| (ProposalId::of(&asked, at(0)), asked))
}

fn change(
    deps: Vec<Hash>,
    by: &str,
    card: &ProposalId,
    second: u32,
    said: Said,
) -> Envelope<InboxEvent> {
    let begun = seal_hash(&Envelope::<InboxEvent>::Genesis(genesis()));
    let event = InboxEvent {
        proposal: card.clone(),
        at: at(second),
        actor: actor(by),
        said,
    };
    Envelope::Change(mk_change(begun, deps, event).expect("a change"))
}

/// The box's Inbox with `written` in it, each signed by the root key, and the phone's key known.
fn office(written: Vec<Envelope<InboxEvent>>) -> Office<Taps, Signed, Door> {
    let root = keys::root();
    let known = [
        (actor("assistant"), root.clone()),
        (actor("device0"), root.clone()),
        (actor("device0"), keys::secret(keys::PHONE).public()),
    ];
    let objects = [added(&genesis(), &known), written].concat();
    let record = Record {
        prints: signed_by(&keys::secret(keys::ROOT), objects)
            .iter()
            .map(canonical_envelope)
            .collect(),
        refused: BTreeMap::new(),
    };
    let writer = Writer {
        run: Run::from([7; 32]),
        actor: actor("assistant"),
        key: Keys {
            key: keys::secret(keys::ROOT),
            root: root.clone(),
            roots: [root.clone()].into(),
        },
        epoch: 0,
    };
    let mut office = Office::open(&InboxVocabulary, writer, "inbox", []).expect("the store opens");
    office.restore(&record).expect("the store goes on");
    office.judging(Door { root })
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

/// What the box says of `written`, posted beside its signature by the key of `seed`.
fn said_of(written: &Envelope<InboxEvent>, seed: &str) -> Option<Verdict> {
    let mut office = office(asking().map(|(_, asking)| asking).into());
    let proof = Envelope::<InboxEvent>::Signed(keys::secret(seed).sign(&seal_hash(written)));
    office
        .receive(
            &(),
            [canonical_envelope(written), canonical_envelope(&proof)],
        )
        .expect("a whole history");
    office.verdict(&seal_hash(written))
}

/// The root key's tap may not send mail, and a key that nobody knows is not heard at all.
#[test]
fn only_the_owners_device_sends() {
    let [(mail, mail_asked), (restore, restore_asked)] = asking();
    let refused = Some(Verdict::Refuses {
        words: OPERATOR_MAY_NOT_SEND.to_owned(),
    });
    let takes = Some(Verdict::Takes);
    let table = [
        (&mail, &mail_asked, perform(), keys::PHONE, takes.clone()),
        (&mail, &mail_asked, perform(), keys::ROOT, refused),
        (&mail, &mail_asked, dismiss(), keys::ROOT, takes.clone()),
        (&restore, &restore_asked, perform(), keys::ROOT, takes),
        (&mail, &mail_asked, perform(), keys::DEDUP, None),
    ];
    for (card, asked, answer, seed, said) in table {
        let over = vec![seal_hash(asked)];
        let tap = change(over, "device0", card, 1, Said::Tapped(answer.clone()));
        assert_eq!(
            said_of(&tap, seed),
            said,
            "{answer:?} of {card:?} by {seed}"
        );
    }
}

/// A device writes taps on cards that the box asked, and nothing else.
#[test]
fn a_device_only_taps() {
    let [(mail, asked), _] = asking();
    let removes = change(vec![seal_hash(&asked)], "device0", &mail, 1, Said::Removed);
    let unasked = ProposalId::new("p0").expect("an id");
    let nobody = change(Vec::new(), "device0", &unasked, 1, Said::Tapped(dismiss()));
    let words = |words: &str| {
        Some(Verdict::Refuses {
            words: words.to_owned(),
        })
    };
    assert_eq!(said_of(&removes, keys::PHONE), words(ONLY_THE_BOX_ASKS));
    assert_eq!(said_of(&nobody, keys::PHONE), words(NOT_HELD));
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
