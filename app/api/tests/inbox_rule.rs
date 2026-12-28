//! The inbox's admission rule ([`InboxRule`]), as the box runs it on a tab's post
//! (`sync::receive_changes`): a tab writes the owner's tap and nothing else.
//!
//! Tests: every signer, card and answer is taken or refused with its reason, and a tab writes
//! nothing of the inbox but a tap. That a retry is answered as held is the shared door's, tested
//! with the lines' (`lines_rule`).

use prodrome_dag::dag::Dag;
use prodrome_data::change::mk_change;
use prodrome_data::event::{Actor, Envelope, Hash, canonical_envelope, seal_hash};
use prodrome_data::genesis::mk_genesis;
use prodrome_data::literal::Datetime;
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
        let mut held: Dag<InboxEvent> = [(begun, genesis)].into_iter().collect();
        let mut filed = |card: Card| {
            let asked = asking(card);
            let proposal = ProposalId::of(&asked, at(0));
            let change = Envelope::Change(
                mk_change(
                    begun,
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
            held.extend([(name, change)]);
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
                self.begun,
                vec![*asking],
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
        .expect("a whole history")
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

/// A tap is taken exactly when a trusted device key signed it, or the root key signed it and it
/// does not perform a card that sends mail; a refusal says why. Over every signer, card and answer.
#[test]
fn only_the_owners_device_sends() {
    let door = Door::new();
    let answers = [perform(), dismiss(), drop_session()];
    for signer in [Signer::Phone, Signer::Root, Signer::Stranger] {
        for card in [Card::Sends, Card::Restores] {
            for (second, answer) in (1..).zip(&answers) {
                let tap = door.tap(card, answer.clone(), second);
                let received = door.signed(&tap, signer);
                let case = format!("{signer:?} {card:?} {answer:?}: {:?}", why(&received));
                let sends = card == Card::Sends && matches!(answer, TapAnswer::Perform { .. });
                match signer {
                    Signer::Phone => assert_eq!(received.outcome.taken.len(), 2, "{case}"),
                    Signer::Root if !sends => {
                        assert_eq!(received.outcome.taken.len(), 2, "{case}");
                    }
                    Signer::Root => {
                        assert!(received.outcome.taken.is_empty(), "{case}");
                        assert!(refused_with(&received, OPERATOR_MAY_NOT_SEND), "{case}");
                    }
                    Signer::Stranger => {
                        assert!(received.outcome.taken.is_empty(), "{case}");
                        assert!(
                            why(&received)
                                .iter()
                                .any(|why| matches!(why, Reason::Unproven(_))),
                            "{case}"
                        );
                    }
                }
            }
        }
    }
}

/// The root key's signature beside a device's takes the device's seat from the tap.
#[test]
fn a_perform_the_root_key_signed_too_sends_nothing() {
    let door = Door::new();
    let tap = door.tap(Card::Sends, perform(), 1);
    let received = Door::post(
        &door.held,
        &[&tap, &Signer::Phone.sign(&tap), &Signer::Root.sign(&tap)],
    );
    assert!(received.outcome.taken.is_empty());
    assert!(
        refused_with(&received, OPERATOR_MAY_NOT_SEND),
        "{:?}",
        why(&received)
    );
}

/// A tab writes nothing of the inbox but a tap: not an asking, not a response, and not a tap of
/// a proposal the box does not hold.
#[test]
fn the_door_takes_the_owners_tap_and_nothing_else() {
    let door = Door::new();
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
            door.begun,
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
