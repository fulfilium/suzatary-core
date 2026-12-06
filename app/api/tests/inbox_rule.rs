//! The inbox's admission rule ([`InboxRule`]), as the box runs it on a tab's post
//! (`sync::receive_changes`): a tab writes the owner's tap and nothing else.
//!
//! Boundary tests: a tap signed by a key the history does not trust, a perform of a card that
//! sends mail signed by the root key, and every kind of change a tab may not write.
//!
//! Laws, over generated posts:
//! - a retry is the same request: however taps are posted and posted again, each is taken once,
//!   by the first post that holds it, and every later post of it is answered as held;
//! - only the owner's device sends: a tap is taken exactly when a trusted device key signed it
//!   or the card sends nothing or the answer performs nothing.

use std::collections::BTreeSet;

use prodrome_dag::dag::Dag;
use prodrome_data::change::mk_change;
use prodrome_data::event::{Actor, Envelope, Hash, canonical_envelope, seal_hash};
use prodrome_data::genesis::mk_genesis;
use prodrome_data::literal::Datetime;
use proptest::prelude::*;
use suzatary_api::sync::{Holding, Reason, Received};
use suzatary_connect::cast::keys;
use suzatary_inbox::drawn::asked;
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::inbox::{Asked, ProposalId};
use suzatary_inbox::secretary::inbox_event::{InboxEvent, Said};
use suzatary_inbox::secretary::inbox_rule::InboxRule;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_inbox::secretary::responded::Responded;
use suzatary_inbox::secretary::sending::OPERATOR_MAY_NOT_SEND;
use suzatary_inbox::secretary::tap_answer::TapAnswer;

fn at(second: u32) -> Datetime {
    Datetime::new(2026, 12, 1, 9, 0, second, 0).expect("an instant")
}

fn device() -> Actor {
    Actor::new("device0").expect("an actor")
}

static TRUSTING: std::sync::LazyLock<suzatary_signatures::signatures::Trusting> =
    std::sync::LazyLock::new(|| {
        let chain = suzatary_stores::stores::phone_trusted(&["device0"]);
        suzatary_signatures::signatures::trust(
            &chain,
            &keys::secret(keys::ROOT),
            &device(),
            &keys::root(),
        )
        .expect("the operator is trusted for the poster");
        suzatary_signatures::signatures::Trusting::held(
            &suzatary_signatures::signatures::Keeping::stores(&[&chain]),
            &keys::root(),
        )
        .expect("reads")
    });

/// Who signed a tap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Signer {
    /// The phone, which the history trusts for `device0`.
    Phone,
    /// The deployment's root key.
    Root,
    /// A key the history has never heard of.
    Stranger,
}

impl Signer {
    fn sign(self, object: &Envelope<InboxEvent>) -> Envelope<InboxEvent> {
        let seed = match self {
            Signer::Phone => keys::PHONE,
            Signer::Root => keys::ROOT,
            Signer::Stranger => keys::DEDUP,
        };
        Envelope::Signed(keys::secret(seed).sign(&seal_hash(object)))
    }
}

/// Which card a tap is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Card {
    /// An email: performing it sends mail.
    Sends,
    /// The restoring of a withdrawn card: performing it sends nothing.
    Restores,
}

/// The box's inbox with two proposals asked, and what a tab of `device0` posts to it.
struct Door {
    held: Dag<InboxEvent>,
    begun: Hash,
    sends: (ProposalId, Hash),
    restores: (ProposalId, Hash),
}

fn asking(card: Card) -> Asked {
    match card {
        Card::Sends => asked(),
        Card::Restores => Asked {
            proposal: Proposal::Act(Act::Restore {
                card: "proposal:default/1".parse().expect("a ref"),
            }),
            ..asked()
        },
    }
}

impl Door {
    fn new() -> Self {
        let genesis: Envelope<InboxEvent> =
            Envelope::Genesis(mk_genesis("inbox", &"0".repeat(32)).expect("a genesis"));
        let begun = seal_hash(&genesis);
        let mut held: Dag<InboxEvent> = [(begun.clone(), genesis)].into_iter().collect();
        let mut filed = |card: Card| {
            let asked = asking(card);
            let proposal = ProposalId::of(&asked, at(0));
            let change = Envelope::Change(
                mk_change(
                    begun.clone(),
                    Vec::new(),
                    InboxEvent {
                        proposal: proposal.clone(),
                        at: at(0),
                        actor: Actor::new("assistant").expect("an actor"),
                        said: Said::Asked(Box::new(asked)),
                    },
                )
                .expect("a change"),
            );
            let name = seal_hash(&change);
            held.extend([(name.clone(), change)]);
            (proposal, name)
        };
        let sends = filed(Card::Sends);
        let restores = filed(Card::Restores);
        Self {
            held,
            begun,
            sends,
            restores,
        }
    }

    fn card(&self, card: Card) -> &(ProposalId, Hash) {
        match card {
            Card::Sends => &self.sends,
            Card::Restores => &self.restores,
        }
    }

    /// A change of `device0` resting on the card's asking.
    fn change(&self, card: Card, said: Said, second: u32) -> Envelope<InboxEvent> {
        let (proposal, asking) = self.card(card);
        Envelope::Change(
            mk_change(
                self.begun.clone(),
                vec![asking.clone()],
                InboxEvent {
                    proposal: proposal.clone(),
                    at: at(second),
                    actor: device(),
                    said,
                },
            )
            .expect("a change"),
        )
    }

    fn tap(&self, card: Card, answer: TapAnswer, second: u32) -> Envelope<InboxEvent> {
        self.change(card, Said::Tapped(answer), second)
    }

    /// What the box does with `objects`, posted against what it holds.
    fn post(held: &Dag<InboxEvent>, objects: &[&Envelope<InboxEvent>]) -> Received {
        let prints: Vec<String> = objects.iter().map(|o| canonical_envelope(o)).collect();
        suzatary_api::sync::receive_changes::<InboxRule>(
            Holding {
                history: held,
                world: &keys::root(),
            },
            &prints,
            &(),
            &device(),
            &TRUSTING,
        )
    }

    /// The change posted beside its signature by `signer`.
    fn signed(&self, change: &Envelope<InboxEvent>, signer: Signer) -> Received {
        Self::post(&self.held, &[change, &signer.sign(change)])
    }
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

fn drop_session() -> TapAnswer {
    TapAnswer::Drop {
        reason: "done elsewhere".to_owned(),
    }
}

fn answers() -> impl Strategy<Value = TapAnswer> {
    prop_oneof![
        ("[a-z ]{0,6}", any::<bool>())
            .prop_map(|(note, always)| TapAnswer::Perform { note, always }),
        "[a-z ]{0,6}".prop_map(|reason| TapAnswer::Dismiss { reason }),
        "[a-z ]{0,6}".prop_map(|reason| TapAnswer::Drop { reason }),
    ]
}

fn cards() -> impl Strategy<Value = Card> {
    prop_oneof![Just(Card::Sends), Just(Card::Restores)]
}

fn signers() -> impl Strategy<Value = Signer> {
    prop_oneof![
        Just(Signer::Phone),
        Just(Signer::Root),
        Just(Signer::Stranger)
    ]
}

/// The words the box refuses `received` with: none where it took the change.
fn why(received: &Received) -> Vec<Reason> {
    received
        .outcome
        .refused
        .iter()
        .map(|refused| refused.reason.clone())
        .collect()
}

/// Whether the rule refused a change of `received` in words that hold `said`.
fn refused_with(received: &Received, said: &str) -> bool {
    why(received)
        .iter()
        .any(|why| matches!(why, Reason::Inadmissible(why) if why.reason.contains(said)))
}

/// A tab's tap of each answer is taken beside a trusted device's signature, and a tab writes
/// nothing else of the inbox: not an asking, not a response, and not a tap of a proposal the
/// box does not hold.
#[test]
fn the_door_takes_the_owners_tap_and_nothing_else() {
    let door = Door::new();
    for (second, answer) in [(1, perform()), (2, dismiss()), (3, drop_session())] {
        let tap = door.tap(Card::Sends, answer, second);
        let received = door.signed(&tap, Signer::Phone);
        assert_eq!(received.outcome.taken.len(), 2, "the tap and its signature");
        assert!(received.outcome.refused.is_empty());
    }
    let box_writes = [
        Said::Asked(Box::new(asked())),
        Said::Responded(Responded::Dismissed {
            reason: "no".to_owned(),
        }),
    ];
    for said in box_writes {
        let change = door.change(Card::Sends, said, 4);
        let received = door.signed(&change, Signer::Phone);
        assert!(received.outcome.taken.is_empty());
        assert!(
            refused_with(&received, "the box alone asks and answers"),
            "{:?}",
            why(&received)
        );
    }
    let unheld = ProposalId::new("pf0f0").expect("an id");
    let tap = Envelope::Change(
        mk_change(
            door.begun.clone(),
            Vec::new(),
            InboxEvent {
                proposal: unheld,
                at: at(5),
                actor: device(),
                said: Said::Tapped(dismiss()),
            },
        )
        .expect("a change"),
    );
    let received = door.signed(&tap, Signer::Phone);
    assert!(received.outcome.taken.is_empty());
    assert!(refused_with(&received, "is not one the box holds"));
}

/// A tap beside a signature of a key the history does not trust is refused as unproven, and a
/// perform of a card that sends mail beside the root key's is refused in the door's own words;
/// the root key may dismiss that card, and may perform a card that sends nothing.
#[test]
fn a_tap_needs_a_trusted_key_and_a_sending_card_the_owners_device() {
    let door = Door::new();
    let perform_sends = door.tap(Card::Sends, perform(), 1);
    let stranger = door.signed(&perform_sends, Signer::Stranger);
    assert!(stranger.outcome.taken.is_empty());
    assert!(
        why(&stranger)
            .iter()
            .any(|why| matches!(why, Reason::Unproven(_)))
    );

    let root = door.signed(&perform_sends, Signer::Root);
    assert!(root.outcome.taken.is_empty());
    assert!(
        refused_with(&root, OPERATOR_MAY_NOT_SEND),
        "{:?}",
        why(&root)
    );

    for tap in [
        door.tap(Card::Sends, dismiss(), 2),
        door.tap(Card::Restores, perform(), 3),
    ] {
        let received = door.signed(&tap, Signer::Root);
        assert_eq!(received.outcome.taken.len(), 2, "{:?}", why(&received));
    }
}

proptest! {
    /// Only the owner's device sends: a tap is taken exactly when a trusted key signed it, and
    /// the root key did not sign a perform of a card that sends mail.
    #[test]
    fn only_the_owners_device_sends(card in cards(), answer in answers(), signer in signers()) {
        let door = Door::new();
        let tap = door.tap(card, answer.clone(), 1);
        let received = door.signed(&tap, signer);
        let sends = card == Card::Sends && matches!(answer, TapAnswer::Perform { .. });
        let expected = match signer {
            Signer::Phone => true,
            Signer::Root => !sends,
            Signer::Stranger => false,
        };
        prop_assert_eq!(!received.outcome.taken.is_empty(), expected, "{:?}", why(&received));
    }

    /// A retry is the same request: taps posted and posted again, in any order and beside any
    /// others, are each taken once, by the first post that holds them, and answered as held by
    /// every later one; the store ends with one object per distinct tap.
    #[test]
    fn a_retry_is_the_same_request(
        script in prop::collection::vec(
            (cards(), prop::sample::select(vec![perform(), dismiss(), drop_session()]), 1u32..3),
            1..12,
        ),
    ) {
        let door = Door::new();
        let mut held = door.held.clone();
        let mut taken_by_post: Vec<BTreeSet<Hash>> = Vec::new();
        let mut distinct: BTreeSet<Hash> = BTreeSet::new();
        for (card, answer, second) in script {
            let tap = door.tap(card, answer, second);
            let name = seal_hash(&tap);
            let signature = Signer::Phone.sign(&tap);
            let received = Door::post(&held, &[&tap, &signature]);
            prop_assert!(received.outcome.refused.is_empty(), "{:?}", why(&received));
            if distinct.insert(name.clone()) {
                prop_assert!(received.outcome.taken.iter().any(|(taken, _)| *taken == name));
                prop_assert!(received.outcome.already.is_empty());
                held.extend([(name.clone(), tap), (seal_hash(&signature), signature)]);
            } else {
                prop_assert!(received.outcome.taken.is_empty());
                prop_assert!(received.outcome.already.contains(&name));
            }
            taken_by_post.push(received.outcome.taken.iter().map(|(n, _)| n.clone()).collect());
        }
        let taken: BTreeSet<Hash> = taken_by_post.into_iter().flatten().collect();
        prop_assert_eq!(held.objects().len(), door.held.objects().len() + 2 * distinct.len());
        prop_assert!(distinct.is_subset(&taken));
    }
}
