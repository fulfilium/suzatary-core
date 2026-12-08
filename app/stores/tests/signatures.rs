use std::collections::BTreeSet;

use prodrome_dag::dag::{Dag, Finding};
use prodrome_dag::sign::{Checks, Proof, Proved, Registrar, Secret};
use prodrome_data::event::{Actor, Envelope, Hash, canonical_envelope, seal_hash};
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_data::sign::{KeyAdded, Signed, mk_key_revoked};
use prodrome_todo::event::mk_completed;
use proptest::prelude::*;

use suzatary_base::chains::{ChainName, ChainPolicy, Naming};
use suzatary_record::record::{ChainEvent, TodoEvent, chain_vocabulary, stored};
use suzatary_signatures::signatures::*;
use suzatary_store::store::Reads as _;
use suzatary_store::store::{Prodrome, Signing, StoreError, sign};
use suzatary_stores::stores::{Faulty, Health, Healthy, InMemory};

use crate::scene::{Verdict, claim, each};

fn key(byte: char) -> Secret {
    Secret::new(&byte.to_string().repeat(64)).expect("a seed")
}

fn root() -> Secret {
    key('9')
}

/// The deployment's two keys: the root, and the agent's own.
fn box_keys() -> BoxKeys {
    BoxKeys::of(
        &root().public(),
        &suzatary_base::capability::Secret::new("9".repeat(64)),
        &suzatary_base::capability::Secret::new("8".repeat(64)),
    )
    .expect("the keys")
}

fn roots() -> Registrar {
    Registrar::Roots([root().public()].into())
}

fn actor(name: &str) -> Actor {
    Actor::new(name).expect("an actor")
}

fn done(todo: &str, by: &str) -> TodoEvent {
    let at = Datetime::new(2026, 10, 5, 9, 0, 0, 0).expect("an instant");
    mk_completed(todo, at, by, "").expect("an event")
}

fn dag<H: Health>(store: &InMemory<ChainEvent, H>) -> Dag<ChainEvent> {
    store.objects().expect("reads").into_iter().collect()
}

fn trust_of<H: Health>(store: &InMemory<ChainEvent, H>) -> Trust {
    Trust::of(&dag(store), &roots())
}

/// `event` appended to `store` and signed by `by`, as a `Signing` store does it.
fn signed<H: Health>(store: &InMemory<ChainEvent, H>, by: &Secret, event: TodoEvent) -> Hash {
    let name = store.append(stored(event)).expect("appends");
    sign(store, by.sign(&name)).expect("signed");
    name
}

/// The registers' key of the store's one prodrome.
fn home<H: Health>(store: &InMemory<ChainEvent, H>) -> prodrome_dag::registers::Genesis {
    let dag = dag(store);
    let genesis = dag.geneses().into_iter().next().expect("begun");
    dag.key(&genesis)
}

/// `store` begun by a write of an actor who never holds a key, so its genesis exists.
fn begun<H: Health>(store: InMemory<ChainEvent, H>) -> InMemory<ChainEvent, H> {
    store
        .append(stored(done("first", "scene")))
        .expect("begins");
    store
}

/// A begun chain; `H` says whether it can be made to fail.
fn fresh<H: Health>() -> InMemory<ChainEvent, H> {
    begun(InMemory::at(chain_vocabulary()))
}

/// `key` registered to `who` by the root.
fn registered<H: Health>(store: &InMemory<ChainEvent, H>, key: &Secret, who: &str) -> Vec<Hash> {
    trust(store, &root(), &actor(who), &key.public()).expect("registered")
}

/// `key` revoked for `who` by the root.
fn revoked<H: Health>(store: &InMemory<ChainEvent, H>, key: &Secret, who: &str) -> Vec<Hash> {
    revoke(store, &root(), &actor(who), &key.public()).expect("revoked")
}

/// What the store's chain says of `key` speaking for `who`.
fn standing<H: Health>(store: &InMemory<ChainEvent, H>, who: &str, key: &Secret) -> KeyStanding {
    trust_of(store).standing(&home(store), &actor(who), &key.public())
}

/// How many objects the store holds.
fn held_in<H: Health>(store: &InMemory<ChainEvent, H>) -> usize {
    store.objects().expect("reads").len()
}

#[test]
fn an_untrusted_key_proves_nothing_until_the_root_registers_it() {
    let store = fresh::<Healthy>();
    let phone = key('1');
    let written = signed(&store, &phone, done("alpha", "ada"));
    let untrusted = Unproven::Untrusted {
        key: phone.public(),
    };
    assert_eq!(trust_of(&store).why(&written), Some(untrusted));
    // A registration nobody signed, or one only the key itself signed, does not count.
    let added = trust(&store, &phone, &actor("ada"), &phone.public()).expect("written");
    assert!(
        !trust_of(&store).proves(&written),
        "a key cannot register itself"
    );
    assert_eq!(standing(&store, "ada", &phone), KeyStanding::Untrusted);
    for name in &added {
        sign(&store, root().sign(name)).expect("signed");
    }
    assert!(
        trust_of(&store).proves(&written),
        "signed offline, registered later"
    );
}

#[test]
fn a_key_proves_only_for_the_actor_it_was_registered_to() {
    let store = fresh::<Healthy>();
    let phone = key('1');
    registered(&store, &phone, "ada");
    let theirs = signed(&store, &phone, done("alpha", "triage"));
    assert!(matches!(
        trust_of(&store).why(&theirs),
        Some(Unproven::Untrusted { .. })
    ));
}

#[test]
fn a_revoked_key_proves_what_it_signed_before_and_nothing_after() {
    let store = fresh::<Faulty>();
    let phone = key('1');
    registered(&store, &phone, "ada");
    let before = signed(&store, &phone, done("alpha", "ada"));
    revoked(&store, &phone, "ada");
    let after = signed(&store, &phone, done("beta", "ada"));
    let reading = trust_of(&store);
    assert!(reading.proves(&before), "its earlier objects still read");
    assert_eq!(
        reading.why(&after),
        Some(Unproven::Revoked {
            key: phone.public()
        })
    );
    assert_eq!(standing(&store, "ada", &phone), KeyStanding::Revoked);
    // Registering it again is the same object: revoked stays revoked.
    registered(&store, &phone, "ada");
    assert!(!trust_of(&store).proves(&after));
}

/// A revoke interrupted between chains is completed: a key one chain holds revoked is revoked on
/// every other that still trusts it, and nothing is written where it already is.
#[test]
fn a_revocation_reaches_every_chain_or_is_completed() {
    let (life, project) = (fresh::<Healthy>(), fresh::<Healthy>());
    let phone = key('1');
    for chain in [&life, &project] {
        registered(chain, &phone, "ada");
    }
    revoked(&life, &phone, "ada");
    let stands = |chain: &InMemory<ChainEvent>| standing(chain, "ada", &phone);
    assert_eq!(
        stands(&project),
        KeyStanding::Trusted,
        "the interrupted state"
    );
    let Keeping::Keyed(keyed) = Keeping::stores(&[&life, &project]) else {
        panic!("two keyed chains");
    };
    let stores = keyed.map(|chain| chain.store);
    let completed = || complete_revocations(&stores, &root());
    assert!(!completed().expect("completed").is_empty());
    assert_eq!(stands(&project), KeyStanding::Revoked);
    assert_eq!(stands(&life), KeyStanding::Revoked);
    assert!(
        completed().expect("again").is_empty(),
        "nothing left to complete"
    );
}

#[test]
fn history_beneath_the_epoch_predates_signatures_and_nothing_after_it_does() {
    let store = fresh::<Healthy>();
    let earlier = store.append(stored(done("alpha", "ada"))).expect("appends");
    registered(&store, &root(), "ada");
    epoch(&store, &root()).expect("the epoch");
    let later = store.append(stored(done("beta", "ada"))).expect("appends");
    let reading = trust_of(&store);
    assert_eq!(reading.provenance(&earlier), Some(Provenance::Predates));
    assert_eq!(
        reading.provenance(&later),
        Some(Provenance::Unproven(Unproven::Unsigned))
    );
    // An epoch nobody the deployment trusts signed is no epoch.
    let unrooted = Trust::of(&dag(&store), &Registrar::Roots([key('5').public()].into()));
    assert_ne!(unrooted.provenance(&earlier), Some(Provenance::Predates));
    // Asked again with an unsigned write since, it refuses rather than absorb the write, and
    // names the repair; once that write is signed, it is the epoch already taken.
    let first = trust_of(&store).epochs().clone();
    let refused = epoch(&store, &root()).expect_err("an unsigned write since");
    assert!(
        refused.to_string().contains("device sign-unsigned"),
        "{refused}"
    );
    let signers = Signers::Held(box_keys());
    let listed = unsigned_writes(&store, &root().public()).expect("listed");
    assert_eq!(
        listed.iter().map(|write| &write.name).collect::<Vec<_>>(),
        vec![&later],
        "exactly the write since the epoch, and nothing beneath it"
    );
    let repaired = sign_unsigned(&store, &signers, &Untrusted::none(), &listed).expect("signed");
    assert_eq!(
        repaired.len(),
        1,
        "the one unsigned write, and nothing beneath the epoch"
    );
    let again: BTreeSet<Hash> = epoch(&store, &root())
        .expect("again")
        .iter()
        .map(|epoch| epoch.name().clone())
        .collect();
    assert_eq!(again, first, "the same epoch, none new");
    assert_eq!(
        trust_of(&store).provenance(&later),
        Some(Provenance::Proven {
            key: root().public()
        })
    );
}

/// How one generated write is signed.
#[derive(Debug, Clone, Copy)]
enum Signer {
    Nobody,
    Registered,
    Stranger,
    Forger,
    RevokedAfter,
}

fn signer() -> impl Strategy<Value = Signer> {
    prop_oneof![
        Just(Signer::Nobody),
        Just(Signer::Registered),
        Just(Signer::Stranger),
        Just(Signer::Forger),
        Just(Signer::RevokedAfter),
    ]
}

fn held<H: Health>(store: &InMemory<ChainEvent, H>, object: &Envelope<ChainEvent>) {
    store
        .accept(&[(seal_hash(object), canonical_envelope(object))])
        .expect("held");
}

proptest! {
    // Each case verifies every signature twice in a debug build; a few dozen cover the cases.
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// The explanation never disagrees with the Prodrome's proof: an object carrying an event
    /// has no reason exactly when it is proven, and the reason is the one its signer earns.
    /// And the reading is a function of the object set: the same objects read in any order
    /// (here, the store's own and a reversed copy) answer alike.
    #[test]
    fn why_is_none_exactly_where_the_proof_proves(signers in proptest::collection::vec(signer(), 1..8)) {
        let store = fresh::<Faulty>();
        let (member, stranger, late) = (key('1'), key('2'), key('3'));
        registered(&store, &member, "ada");
        registered(&store, &late, "ada");
        let mut written: Vec<(Hash, Signer)> = Vec::new();
        for (n, signer) in signers.iter().enumerate() {
            let name = store.append(stored(done(&format!("todo{n}"), "ada"))).expect("appends");
            match signer {
                // A late key signs after its revocation, below.
                Signer::Nobody | Signer::RevokedAfter => {}
                Signer::Registered => { sign(&store, member.sign(&name)).expect("signed"); }
                Signer::Stranger => { sign(&store, stranger.sign(&name)).expect("signed"); }
                Signer::Forger => {
                    let other = Hash::new("a".repeat(64)).expect("a name");
                    held(&store, &Envelope::Signed(Signed { object: name.clone(), ..member.sign(&other) }));
                }
            }
            written.push((name, *signer));
        }
        revoked(&store, &late, "ada");
        for (name, signer) in &written {
            if matches!(signer, Signer::RevokedAfter) {
                sign(&store, late.sign(name)).expect("signed");
            }
        }
        let reading = trust_of(&store);
        let reversed: Dag<ChainEvent> = store.objects().expect("reads").into_iter().rev().collect();
        let again = Trust::of(&reversed, &roots());
        for (name, signer) in &written {
            prop_assert_eq!(reading.why(name).is_none(), reading.proves(name));
            prop_assert_eq!(reading.provenance(name), again.provenance(name));
            let expected = match signer {
                Signer::Registered => None,
                Signer::Nobody => Some(Unproven::Unsigned),
                Signer::Stranger => Some(Unproven::Untrusted { key: stranger.public() }),
                Signer::Forger => Some(Unproven::Forged),
                Signer::RevokedAfter => Some(Unproven::Revoked { key: late.public() }),
            };
            prop_assert_eq!(reading.why(name), expected);
        }
    }
}

/// A `Signing` store signs every append, so once its key is registered nothing it writes is
/// unproven, and a replayed append writes nothing new, its signature included.
#[test]
fn a_signing_store_writes_nothing_unsigned() {
    let phone = key('1');
    let signer = suzatary_store::store::Signer::Key(key('1').into());
    let store = Signing::new(fresh::<Healthy>(), signer);
    registered(store.inner(), &phone, "ada");
    let written = store.append(stored(done("alpha", "ada"))).expect("appends");
    let count = held_in(store.inner());
    assert_eq!(
        store.append(stored(done("alpha", "ada"))).expect("a twin"),
        written
    );
    assert_eq!(held_in(store.inner()), count);
    let reading = trust_of(store.inner());
    assert!(reading.proves(&written));
}

/// A chain that adopts signatures keeps `verify` quiet about its history and loud about an
/// unsigned write after the epoch.
#[test]
fn adopting_signatures_makes_history_earlier_and_a_later_unsigned_write_a_finding() {
    let store = fresh::<Healthy>();
    let earlier = store.append(stored(done("alpha", "ada"))).expect("appends");
    let keys = box_keys();
    let policy = chain_trusting(Untrusted::of([actor("triage")]));
    adopt(&store, &keys, &policy).expect("adopted");
    let findings = || findings_of(&dag(&store), &policy.untrusted);
    assert!(findings().is_empty(), "{:?}", findings());
    assert_eq!(
        trust_of(&store).provenance(&earlier),
        Some(Provenance::Predates)
    );
    assert_eq!(
        standing(&store, "triage", keys.agent()),
        KeyStanding::Trusted
    );
    assert_eq!(
        standing(&store, "ada", keys.agent()),
        KeyStanding::Untrusted,
        "the agent's key speaks for the agent alone"
    );
    let later = store.append(stored(done("beta", "ada"))).expect("appends");
    assert!(matches!(
        findings().as_slice(),
        [Finding::Unsigned { object, .. }] if *object == later
    ));
    sign(&store, keys.root().sign(&later)).expect("signed");
    assert!(findings().is_empty());
}

/// A chain as the instance sample writes it, `untrusted` named or empty: the agent's actor is
/// the agent key's either way.
fn chain_trusting(untrusted: Untrusted) -> ChainPolicy {
    ChainPolicy {
        name: ChainName::new("life").expect("a slug"),
        untrusted,
        roster: [actor("ada"), actor("assistant"), actor("triage")]
            .into_iter()
            .collect(),
        root: root().public(),
        naming: Naming::AsActs,
    }
}

/// ADOPTION REGISTERS EACH ACTOR WITH THE KEY ITS WRITES ARE SIGNED BY, under either policy the
/// instance file may name: after it, the agent's write as its actor is proven and the box's key
/// speaking as that actor is not.
#[test]
fn adoption_registers_each_actor_with_the_key_that_signs_its_writes() -> Verdict {
    use KeyStanding::{Trusted, Untrusted as Not};
    let policies = [Untrusted::none(), Untrusted::of([actor("triage")])];
    each(policies, |untrusted| {
        let store = fresh::<Faulty>();
        let keys = box_keys();
        let policy = chain_trusting(untrusted.clone());
        adopt(&store, &keys, &policy).expect("adopted");
        let (agent, boxs) = (keys.agent(), keys.root());
        let standings = [
            ("the agent's key for its actor", "triage", agent, Trusted),
            ("the box's key for the agent's actor", "triage", boxs, Not),
            ("the box's key for the owner", "ada", boxs, Trusted),
            ("the agent's key for the owner", "ada", agent, Not),
            (
                "the box's key for the assistant",
                "assistant",
                boxs,
                Trusted,
            ),
            ("the agent's key for the assistant", "assistant", agent, Not),
        ];
        for (step, who, key, want) in standings {
            claim(step, &standing(&store, who, key), &want)?;
        }

        let agents = signed(&store, agent, done("alpha", "triage"));
        let boxed = signed(&store, boxs, done("beta", "triage"));
        let reading = trust_of(&store);
        prop_assert!(reading.proves(&agents), "{:?}", reading.why(&agents));
        let untrusted_box = Unproven::Untrusted { key: boxs.public() };
        claim(
            "what the box's key signed as the agent",
            &reading.why(&boxed),
            &Some(untrusted_box),
        )?;
        let findings = findings_of(&dag(&store), &policy.untrusted);
        prop_assert!(
            matches!(findings.as_slice(), [Finding::Unsigned { object, .. }] if *object == boxed),
            "{findings:?}"
        );
        Ok(())
    })
}

/// The signer a box writer holds for an actor is the key adoption registered for it.
#[test]
fn a_writer_signs_as_each_actor_with_the_key_adoption_registered() {
    let keys = box_keys();
    let signers = Signers::Held(keys.clone());
    let key = |who: &str| match signers.for_actor(&actor(who), &Untrusted::none()) {
        suzatary_store::store::Signer::Key(key) => key.public(),
        suzatary_store::store::Signer::Refusing(_) | suzatary_store::store::Signer::Unsigned => {
            panic!("no key for {who}")
        }
    };
    assert_eq!(key("triage"), keys.agent().public());
    assert_eq!(key("ada"), keys.root().public());
}

/// A REVOCATION IS PER (ACTOR, KEY): the box's key revoked for the agent's actor leaves it
/// speaking for every other actor, before and after, and what it signed as the agent's actor
/// before stays proven. Revoked twice, it is revoked once.
#[test]
fn revoking_a_key_for_one_actor_leaves_its_other_actors_trusted() {
    let store = fresh::<Faulty>();
    let keys = box_keys();
    for who in ["ada", "assistant", "triage"] {
        registered(&store, keys.root(), who);
    }
    let earlier = signed(&store, keys.root(), done("alpha", "triage"));
    let owners = signed(&store, keys.root(), done("beta", "ada"));
    let trusted_for_box = || trusted_for(&store, &keys.root().public(), &keys.root().public());
    // Read, and so kept by the store's heads, before the revocation moves them.
    assert!(trusted_for_box().expect("reads").contains(&actor("triage")));
    assert_eq!(
        revoked(&store, keys.root(), "triage").len(),
        1,
        "one prodrome, one revocation"
    );
    let later = signed(&store, keys.root(), done("gamma", "triage"));
    let owners_later = signed(&store, keys.root(), done("delta", "ada"));
    let assistants_later = signed(&store, keys.root(), done("epsilon", "assistant"));

    let reading = trust_of(&store);
    assert_eq!(
        standing(&store, "triage", keys.root()),
        KeyStanding::Revoked
    );
    assert_eq!(standing(&store, "ada", keys.root()), KeyStanding::Trusted);
    assert_eq!(
        standing(&store, "assistant", keys.root()),
        KeyStanding::Trusted
    );
    for proven in [&earlier, &owners, &owners_later, &assistants_later] {
        assert!(reading.proves(proven), "{:?}", reading.why(proven));
    }
    assert_eq!(
        reading.why(&later),
        Some(Unproven::Revoked {
            key: keys.root().public()
        })
    );
    assert_eq!(
        trusted_for_box().expect("reads"),
        [actor("ada"), actor("assistant")].into_iter().collect()
    );
    let count = held_in(&store);
    assert!(
        revoked(&store, keys.root(), "triage").is_empty(),
        "revoked twice is revoked once"
    );
    assert_eq!(held_in(&store), count);
}

/// A store adopted before custody (the box's key for every actor) adopted again registers the
/// agent's key for its actor, and its repair revokes the box's key for that actor alone; both
/// asked again do nothing.
#[test]
fn adopting_again_and_repairing_converge_on_custody_and_then_do_nothing() {
    let store = fresh::<Healthy>();
    let keys = box_keys();
    let policy = chain_trusting(Untrusted::none());
    for who in &policy.roster {
        trust(&store, keys.root(), who, &keys.root().public()).expect("registered as before");
    }
    epoch(&store, keys.root()).expect("the epoch");

    let adoption = adopt(&store, &keys, &policy).expect("adopted again");
    assert_eq!(
        adoption.registered,
        vec![(actor("triage"), keys.agent().public())]
    );
    assert_eq!(
        revoke_misplaced(&store, &keys, &policy).expect("repaired"),
        vec![(actor("triage"), keys.root().public())]
    );
    let count = held_in(&store);
    assert!(
        adopt(&store, &keys, &policy)
            .expect("again")
            .registered
            .is_empty()
    );
    assert!(
        revoke_misplaced(&store, &keys, &policy)
            .expect("again")
            .is_empty()
    );
    assert_eq!(held_in(&store), count, "nothing written");
    let reading = trust_of(&store);
    for who in &policy.roster {
        let custody = Custody::of(who, &policy.untrusted);
        let standing =
            |custody| reading.standing(&home(&store), who, &keys.of_custody(custody).public());
        assert_eq!(standing(custody), KeyStanding::Trusted, "{who}");
        assert_ne!(standing(custody.other()), KeyStanding::Trusted, "{who}");
    }
}

/// One step of a generated history.
#[derive(Debug, Clone, Copy)]
enum Step {
    /// A write, signed by key 1 to 3, by nobody (0) or by key 1's signature of another object (4).
    Write(u8),
    /// Key 1 to 3 registered by the root, or (`false`) by a key that is no root.
    Register(u8, bool),
    /// Key 1 to 3 revoked by the root, standing behind every signature it made so far.
    Revoke(u8),
    /// Key 1 to 3 revoked by the root, standing behind nothing.
    RevokeAll(u8),
    /// The root's epoch, where one may be taken.
    Epoch,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        4 => (0..5_u8).prop_map(Step::Write),
        2 => (1..4_u8, any::<bool>()).prop_map(|(key, rooted)| Step::Register(key, rooted)),
        1 => (1..4_u8).prop_map(Step::Revoke),
        1 => (1..4_u8).prop_map(Step::RevokeAll),
        1 => Just(Step::Epoch),
    ]
}

fn numbered(n: u8) -> Secret {
    key(char::from(b'0' + n))
}

/// `object` held in `store` and signed by `by`.
fn written_by<H: Health>(
    store: &InMemory<ChainEvent, H>,
    by: &Secret,
    object: &Envelope<ChainEvent>,
) {
    held(store, object);
    sign(store, by.sign(&seal_hash(object))).expect("signed");
}

fn taken<H: Health>(store: &InMemory<ChainEvent, H>, step: Step, n: usize) {
    let genesis = home(store).expect("a prodrome begun with a genesis");
    match step {
        Step::Write(by) => {
            let name = store
                .append(stored(done(&format!("todo{n}"), "ada")))
                .expect("appends");
            match by {
                0 => {}
                4 => held(
                    store,
                    &Envelope::Signed(Signed {
                        object: name,
                        ..numbered(1).sign(&genesis)
                    }),
                ),
                by => {
                    sign(store, numbered(by).sign(&name)).expect("signed");
                }
            }
        }
        Step::Register(by, true) => {
            registered(store, &numbered(by), "ada");
        }
        Step::Register(by, false) => {
            let added = KeyAdded {
                genesis,
                actor: actor("ada"),
                key: numbered(by).public(),
            };
            written_by(store, &key('5'), &Envelope::KeyAdded(added));
        }
        Step::Revoke(by) => {
            revoked(store, &numbered(by), "ada");
        }
        Step::RevokeAll(by) => {
            let revocation = mk_key_revoked(genesis, vec![], actor("ada"), numbered(by).public());
            written_by(
                store,
                &root(),
                &Envelope::KeyRevoked(revocation.expect("a revocation")),
            );
        }
        // Refused once an unsigned write follows the epoch, which is the history still.
        Step::Epoch => {
            let _ = epoch(store, &root());
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// THE READING IS THE PRODROME'S PROOF, AND THE TABLE IS INVISIBLE. Over generated histories
    /// of writes signed honestly, by strangers or forged, keys registered by the root or by
    /// nobody, revoked keeping what they signed or keeping nothing, and epochs, under the root
    /// and under anyone: what the reading proves is exactly what `Proof::of` proves; a reading
    /// through a warm table (one that read half the history before, and keeps one to three checks
    /// or many) is the cold reading, whole; and the reading is a function of the object set (the
    /// objects in reverse read alike).
    #[test]
    fn trust_through_any_table_is_the_cold_proof(
        steps in proptest::collection::vec(step(), 1..24),
        capacity in prop_oneof![1..4_usize, Just(KEPT_CHECKS)],
    ) {
        let store = fresh::<Faulty>();
        let warm = Checks::new(capacity);
        for (n, step) in steps.iter().enumerate() {
            taken(&store, *step, n);
            if n == steps.len() / 2 {
                let _ = Trust::through(&dag(&store), &roots(), &warm);
            }
        }
        let history = dag(&store);
        let reversed: Dag<ChainEvent> = store.objects().expect("reads").into_iter().rev().collect();
        for registrar in [roots(), Registrar::Anyone] {
            let cold = Trust::through(&history, &registrar, &Checks::new(KEPT_CHECKS));
            let proof = Proof::of(&history, &registrar);
            for name in history.objects().keys() {
                prop_assert_eq!(cold.proves(name), proof.proves(name), "{}", name);
            }
            prop_assert_eq!(&Trust::through(&history, &registrar, &warm), &cold);
            prop_assert_eq!(&Trust::through(&reversed, &registrar, &warm), &cold);
            prop_assert_eq!(&Trust::of(&history, &registrar), &cold);
        }
    }
}

/// A REVOCATION IS READ AT ONCE, and an unmoved chain is read once: the door's reading of a
/// chain is kept by its heads, so asked twice it is the same reading, and a key revoked between
/// two asks is refused on the second, since the revocation is an object and moves the heads.
#[test]
fn a_key_revoked_between_two_asks_is_refused_on_the_second() {
    let store = fresh::<Healthy>();
    let phone = key('1');
    registered(&store, &phone, "ada");
    let request = phone.sign(&prodrome_memo::name(b"a request", []));
    let first = Trust::held(&store, &roots()).expect("reads");
    assert_eq!(first.admits(first.home(), &actor("ada"), &request), Ok(()));
    let again = Trust::held(&store, &roots()).expect("reads");
    assert!(
        std::sync::Arc::ptr_eq(&first, &again),
        "an unmoved chain is read once"
    );
    revoked(&store, &phone, "ada");
    let after = Trust::held(&store, &roots()).expect("reads");
    assert_eq!(
        after.admits(after.home(), &actor("ada"), &request),
        Err(Unproven::Revoked {
            key: phone.public()
        })
    );
}

/// A SIGNATURE VOUCHES FOR A HUSK AND PROVES NONE (the Prodrome's law 77): a line signed by a key
/// registered to its actor, then held as its husk, reads as vouched for by that key, as the
/// Prodrome's `Proof` reads it; it is never proven, and the sentence a page shows of it does not
/// say signed or proven, while the same line held whole is proven.
#[test]
fn a_signed_line_held_as_its_husk_is_vouched_for_and_not_proven() {
    use prodrome_data::husk::{HuskObject, Sender};
    use suzatary_lines::secretary::line_event::{LineEvent, LineVocabulary};

    let phone = key('1');
    let genesis: Envelope<LineEvent> = Envelope::Genesis(
        prodrome_data::genesis::mk_genesis("lines", &"0".repeat(32)).expect("a genesis"),
    );
    let registered: Envelope<LineEvent> = Envelope::KeyAdded(KeyAdded {
        genesis: seal_hash(&genesis),
        actor: actor("ada"),
        key: phone.public(),
    });
    let opened = suzatary_conversations::secretary::store::Entry::Opened {
        at: Datetime::new(2026, 10, 5, 9, 0, 0, 0).expect("an instant"),
        title: suzatary_memory::secretary::words::Words::kept("Vouched".to_owned()),
        model: "scripted".to_owned(),
        kind: suzatary_conversations::secretary::store::Kind::Topic,
    };
    let id =
        suzatary_base::conversation_id::ConversationId::new("2026-10-05-vouched").expect("a slug");
    let counting = suzatary_testkit::world::Counting::default();
    let (line, _) = LineEvent::write(id, actor("ada"), 0, &opened, &counting).expect("a line");
    let change =
        prodrome_data::change::mk_change(seal_hash(&genesis), Vec::new(), line).expect("a change");
    let husk = HuskObject::of(&change).expect("a line with words has a husk");
    let whole = Envelope::Change(change);
    let name = seal_hash(&whole);
    let signature: Envelope<LineEvent> = Envelope::Signed(phone.sign(&name));
    let held = |line: String| {
        let prints = [
            (seal_hash(&genesis), canonical_envelope(&genesis)),
            (seal_hash(&registered), canonical_envelope(&registered)),
            (name.clone(), line),
            (seal_hash(&signature), canonical_envelope(&signature)),
        ];
        Dag::<LineEvent>::from_prints(
            &LineVocabulary,
            prints
                .into_iter()
                .map(|(name, print)| (name, Ok(print.into_bytes()))),
            Sender::Keeper,
        )
    };
    let husked = held(husk.print());
    assert!(husked.husks().contains(&name), "held as its husk");
    let trust = Trust::of(&husked, &Registrar::Anyone);
    assert_eq!(
        Proof::of(&husked, &Registrar::Anyone).standing(&name),
        Proved::Vouched
    );
    assert!(!trust.proves(&name), "a signature proves no husk");
    assert_eq!(trust.why(&name), None, "and it is not unproven either");
    let provenance = trust.provenance(&name).expect("it carries an event");
    assert_eq!(
        provenance,
        Provenance::Vouched {
            key: phone.public()
        }
    );
    let said = provenance.said();
    assert!(
        !said.contains("proven") && !said.starts_with("signed"),
        "a page says no husk is proven or signed: {said}"
    );
    let whole = Trust::of(&held(canonical_envelope(&whole)), &Registrar::Anyone);
    assert_eq!(
        whole.provenance(&name),
        Some(Provenance::Proven {
            key: phone.public()
        })
    );
}

/// What one chain of a generated deployment holds of the phone's key.
#[derive(Debug, Clone, Copy)]
enum Chained {
    /// A chain that keeps keys, the key standing so on it.
    Private(Standing),
    /// A public chain, holding these key objects as no real public store could.
    Public(Held),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    Unregistered,
    Trusted,
    Revoked,
    /// Trusted for another actor.
    Elsewhere,
    /// The store does not read.
    Unread,
}

#[derive(Debug, Clone, Copy)]
enum Held {
    Nothing,
    KeyAdded,
    KeyRevoked,
}

/// The door's answer, comparable.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Answer {
    Admitted,
    Keyless,
    Unread(String),
    Revoked,
    Untrusted,
}

/// A chain's store that does not read.
struct Unreadable;

fn gone() -> &'static str {
    "the disk is gone"
}

impl suzatary_store::store::Reads<ChainEvent> for Unreadable {
    fn objects(&self) -> Result<Vec<(Hash, Envelope<ChainEvent>)>, StoreError> {
        Err(StoreError::unreadable("chain", gone()))
    }

    fn excluded(&self) -> Result<BTreeSet<Hash>, StoreError> {
        Err(StoreError::unreadable("chain", gone()))
    }

    fn tips(&self) -> Result<Vec<Hash>, StoreError> {
        Err(StoreError::unreadable("chain", gone()))
    }

    fn verify(&self) -> Vec<String> {
        vec![gone().to_owned()]
    }
}

impl Prodrome<ChainEvent> for Unreadable {
    fn append(&self, _: ChainEvent) -> Result<Hash, StoreError> {
        Err(StoreError::unwritable("chain", gone()))
    }

    fn accept(&self, _: &[(Hash, String)]) -> Result<Vec<Hash>, StoreError> {
        Err(StoreError::unwritable("chain", gone()))
    }

    fn locked(&self) -> Result<Box<dyn suzatary_store::store::WriteLock + '_>, StoreError> {
        Err(StoreError::unwritable("chain", gone()))
    }
}

fn chained() -> impl Strategy<Value = Chained> {
    prop_oneof![
        prop_oneof![
            Just(Standing::Unregistered),
            Just(Standing::Trusted),
            Just(Standing::Revoked),
            Just(Standing::Elsewhere),
            Just(Standing::Unread),
        ]
        .prop_map(Chained::Private),
        prop_oneof![
            Just(Held::Nothing),
            Just(Held::KeyAdded),
            Just(Held::KeyRevoked)
        ]
        .prop_map(Chained::Public),
    ]
}

/// THE DOOR'S RULE: no keyed chain proves nothing; a keyed chain that does not read is said as
/// such; a revocation on any keyed chain wins; else trusted exactly where every keyed chain
/// trusts. Public chains are not in it.
fn ruled(chains: &[Chained]) -> Answer {
    let keyed: Vec<(usize, Standing)> = chains
        .iter()
        .enumerate()
        .filter_map(|(n, chain)| match chain {
            Chained::Private(standing) => Some((n, *standing)),
            Chained::Public(_) => None,
        })
        .collect();
    if keyed.is_empty() {
        return Answer::Keyless;
    }
    if let Some((n, _)) = keyed
        .iter()
        .find(|(_, standing)| *standing == Standing::Unread)
    {
        return Answer::Unread(format!("c{n}"));
    }
    if keyed
        .iter()
        .any(|(_, standing)| *standing == Standing::Revoked)
    {
        return Answer::Revoked;
    }
    if keyed
        .iter()
        .all(|(_, standing)| *standing == Standing::Trusted)
    {
        Answer::Admitted
    } else {
        Answer::Untrusted
    }
}

/// A store's answer to an object `signed` signs as ada.
fn accepted(keeping: &Keeping<Keeper<'_>>, signed: &Signed) -> Answer {
    match Trusting::held(keeping, &root().public()) {
        Err(unread) => Answer::Unread(unread.chain.to_string()),
        Ok(trusting) => match trusting.admits(&actor("ada"), signed) {
            Ok(()) => Answer::Admitted,
            Err(Unproven::Revoked { .. }) => Answer::Revoked,
            Err(Unproven::Untrusted { .. }) => Answer::Untrusted,
            Err(other @ (Unproven::Unsigned | Unproven::Forged)) => {
                panic!("a verifying signature refused as {other:?}")
            }
        },
    }
}

/// The door's answer to a request the phone signed as ada, and a store's answer to an object it
/// signed as ada, over a deployment of `chains`.
fn door(chains: &[Chained]) -> (Answer, Answer) {
    let phone = key('1');
    let stores: Vec<Box<dyn Prodrome<ChainEvent>>> = chains
        .iter()
        .map(|chain| -> Box<dyn Prodrome<ChainEvent>> {
            let (standing, held) = match chain {
                Chained::Private(Standing::Unread) => return Box::new(Unreadable),
                Chained::Private(standing) => (*standing, Held::Nothing),
                Chained::Public(held) => (Standing::Unregistered, *held),
            };
            let store = fresh::<Healthy>();
            match (standing, held) {
                (Standing::Trusted, _) | (_, Held::KeyAdded) => {
                    registered(&store, &phone, "ada");
                }
                (Standing::Revoked, _) | (_, Held::KeyRevoked) => {
                    registered(&store, &phone, "ada");
                    revoked(&store, &phone, "ada");
                }
                (Standing::Elsewhere, _) => {
                    registered(&store, &phone, "bob");
                }
                (Standing::Unregistered | Standing::Unread, Held::Nothing) => {}
            }
            Box::new(store)
        })
        .collect();
    let policies: Vec<ChainPolicy> = chains
        .iter()
        .enumerate()
        .map(|(n, chain)| ChainPolicy {
            name: ChainName::new(format!("c{n}")).expect("a slug"),
            naming: match chain {
                Chained::Private(_) => Naming::AsActs,
                Chained::Public(_) => Naming::Published(std::collections::BTreeMap::new()),
            },
            ..chain_trusting(Untrusted::none())
        })
        .collect();
    let paired = Keeping::of(policies.iter().zip(&stores), |pair| pair.0);
    let keeping = paired.map(|(policy, store)| Keeper {
        name: policy.name.clone(),
        store: store.as_ref(),
    });
    let (at, nonce, body) = (
        "2026-09-02T12:00:00.000Z",
        "0123456789abcdef0123456789abcdef",
        b"{}",
    );
    let name = request_name(
        "POST",
        "/api/act",
        at,
        nonce,
        &body_digest(body),
        phone.public().as_str(),
    );
    let signed = phone.sign(&name);
    let now = chrono::DateTime::parse_from_rfc3339(at)
        .expect("an instant")
        .with_timezone(&chrono::Utc);
    let asking = Asking::of(
        &Request {
            method: "POST",
            target: "/api/act",
            at: Some(at),
            nonce: Some(nonce),
            body,
            key: Some(signed.key.as_str()),
            signature: Some(signed.signature.as_str()),
        },
        actor("ada"),
        now,
    )
    .expect("a well-formed request");
    let accepted = accepted(&keeping, &signed);
    let asked = match asking.trusted(&keeping, &root().public()) {
        Ok(_) => Answer::Admitted,
        Err(Unadmitted::Keyless) => Answer::Keyless,
        Err(Unadmitted::Unread(unread)) => Answer::Unread(unread.chain.to_string()),
        Err(Unadmitted::Unproven(Unproven::Revoked { key })) => {
            assert_eq!(key, phone.public());
            Answer::Revoked
        }
        Err(Unadmitted::Unproven(Unproven::Untrusted { key })) => {
            assert_eq!(key, phone.public());
            Answer::Untrusted
        }
        Err(Unadmitted::Unproven(other @ (Unproven::Unsigned | Unproven::Forged))) => {
            panic!("a verifying signature refused as {other:?}")
        }
    };
    (asked, accepted)
}

proptest! {
    /// THE DOOR'S LAW, over generated deployments: any mix of private and public chains, the
    /// phone's key in any standing on each keyed chain, and the public chains holding key objects
    /// no real public store takes. The door answers exactly what the rule says, and emptying
    /// every public chain moves no answer. A store taking an object the phone signed answers as
    /// the door does, and a key revoked on one keyed chain is refused on all of them.
    #[test]
    fn the_door_admits_exactly_what_the_keyed_chains_prove(
        chains in proptest::collection::vec(chained(), 0..6)
    ) {
        let (answer, accepted) = door(&chains);
        let ruled = ruled(&chains);
        prop_assert_eq!(&answer, &ruled);
        // With no keyed chain no key is trusted, which the door says as `Keyless`.
        let taken = if ruled == Answer::Keyless { Answer::Untrusted } else { ruled };
        prop_assert_eq!(&accepted, &taken);
        let emptied: Vec<Chained> = chains
            .iter()
            .map(|chain| match chain {
                Chained::Public(_) => Chained::Public(Held::Nothing),
                Chained::Private(standing) => Chained::Private(*standing),
            })
            .collect();
        prop_assert_eq!((answer, accepted), door(&emptied));
    }
}
