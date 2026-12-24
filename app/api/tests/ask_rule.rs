//! The asks store's admission rule ([`AskRule`]), as the box runs it on a tab's post
//! (`sync::receive_changes`): a tab writes an ask, named by what it says, and nothing else.

use prodrome_dag::dag::Dag;
use prodrome_data::change::mk_change;
use prodrome_data::event::{
    Actor, Envelope, Hash, canonical, canonical_envelope, parse_event, seal_hash,
};
use prodrome_data::genesis::mk_genesis;
use prodrome_data::literal::Datetime;
use prodrome_data::schema::Schema as _;
use suzatary_api::sync::{Holding, Reason, Received};
use suzatary_connect::cast::keys;
use suzatary_memory::secretary::memory::FactId;
use suzatary_store::receipt::{Grounds, refused};
use suzatary_stores::asks::{Answer, Ask, AskEvent, AskRule, AskVocabulary};
use suzatary_stores::stores::Kind;
use suzatary_triage::mail::watch::WatchId;

fn at(second: u32) -> Datetime {
    Datetime::new(2026, 12, 1, 9, 0, second, 0).expect("an instant")
}

fn device() -> Actor {
    Actor::new("device0").expect("an actor")
}

static TRUSTING: std::sync::LazyLock<suzatary_signatures::signatures::Trusting> =
    std::sync::LazyLock::new(|| {
        let chain = suzatary_stores::stores::phone_trusted(&["device0"]);
        suzatary_signatures::signatures::Trusting::held(
            &suzatary_signatures::signatures::Keeping::stores(&[&chain]),
            &keys::root(),
        )
        .expect("reads")
    });

fn asks() -> [Ask; 6] {
    [
        Ask::Forget { fact: FactId(3) },
        Ask::Retract {
            node: Hash::new("ab".repeat(32)).expect("a name"),
        },
        Ask::CancelWatch {
            watch: WatchId::new("0123456789abcdef").expect("a watch"),
        },
        Ask::Register {
            platform: suzatary_signatures::devices::Platform::Android,
            token: suzatary_signatures::devices::PushToken::new("a-token").expect("a token"),
        },
        Ask::Build {
            todo: "todo:life/reply".parse().expect("a ref"),
        },
        Ask::Replace {
            handle: suzatary_stores::asks::SecretHandle::new("0123456789abcdef").expect("a handle"),
        },
    ]
}

/// What the box does with one change of the asks, posted beside the signature of `seed`.
fn post(event: AskEvent, seed: Option<&str>) -> Received {
    let genesis: Envelope<AskEvent> =
        Envelope::Genesis(mk_genesis("asks", &"0".repeat(32)).expect("a genesis"));
    let begun = seal_hash(&genesis);
    let held: Dag<AskEvent> = [(begun, genesis)].into_iter().collect();
    let change = Envelope::Change(mk_change(begun, Vec::new(), event).expect("a change"));
    let mut prints = vec![canonical_envelope(&change)];
    if let Some(seed) = seed {
        let signed: Envelope<AskEvent> =
            Envelope::Signed(keys::secret(seed).sign(&seal_hash(&change)));
        prints.push(canonical_envelope(&signed));
    }
    suzatary_api::sync::receive_changes::<AskRule>(
        Holding {
            history: &held,
            world: &(),
        },
        &prints,
        &(),
        &device(),
        &TRUSTING,
    )
    .expect("a whole history")
}

fn refused_with(received: &Received, said: &str) -> bool {
    received
        .outcome
        .refused
        .iter()
        .any(|why| matches!(&why.reason, Reason::Inadmissible(why) if why.reason.contains(said)))
}

/// What the box writes, as a tab would write it: under the tab's own actor, which the shared rule
/// requires of every post, so that only this rule can refuse it.
fn as_device(event: &AskEvent) -> AskEvent {
    let print = canonical(event).replace("'box'", "'device0'");
    parse_event(&AskVocabulary, &print).expect("it reads as the tab's")
}

/// The ask as a tab would write it with a name that is not its own.
fn misnamed(ask: Ask) -> AskEvent {
    let event = AskEvent::asked(ask, at(1), device());
    let print = canonical(&event).replace(&event.key().to_hex(), &"f".repeat(64));
    parse_event(&AskVocabulary, &print).expect("a misnamed ask still reads")
}

/// A tab's ask is taken exactly when it is named by what it says and a trusted device key signed
/// it; an answer, a refusal and an ask under another name are refused, in the rule's words.
#[test]
fn the_door_takes_an_ask_named_by_what_it_says_and_nothing_else() {
    for ask in asks() {
        let asked = || AskEvent::asked(ask.clone(), at(1), device());
        let taken = post(asked(), Some(keys::PHONE));
        assert_eq!(
            taken.outcome.taken.len(),
            2,
            "{ask:?}: {:?}",
            taken.outcome.refused
        );
        assert!(
            post(asked(), None).outcome.taken.is_empty(),
            "{ask:?} needs a signature"
        );
        assert!(
            post(asked(), Some(keys::DEDUP)).outcome.taken.is_empty(),
            "{ask:?} by a key nobody trusts"
        );
        let renamed = post(misnamed(ask.clone()), Some(keys::PHONE));
        assert!(
            refused_with(&renamed, "an ask is named by what it says"),
            "{ask:?}"
        );
        let answered = AskEvent::answered(
            AskEvent::name_of(&ask, at(1), &device()),
            Answer::Done,
            at(2),
        );
        assert!(
            post(answered.clone(), Some(keys::PHONE))
                .outcome
                .taken
                .is_empty()
        );
        let received = post(as_device(&answered), Some(keys::PHONE));
        assert!(
            refused_with(&received, "the box alone answers and refuses"),
            "{ask:?}"
        );
    }
    let refusal = AskEvent::from(refused(
        Hash::new("cd".repeat(32)).expect("a name"),
        at(3),
        suzatary_stores::asks::keeper(),
        (Kind::Topics, Grounds::Final),
        "no".to_owned(),
    ));
    let received = post(as_device(&refusal), Some(keys::PHONE));
    assert!(refused_with(&received, "the box alone answers and refuses"));
}
