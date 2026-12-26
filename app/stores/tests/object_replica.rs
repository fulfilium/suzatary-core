//! A store of objects as a device holds it (`replica::objects`): every move is a join, so the
//! frames of any history, taken in any order and any number of times, rebuild the replica that
//! made them, which is the law two tabs converge by; its snapshot and frames read back to what
//! they printed; and what the replica wrote stays readable and unsent until the box answers,
//! whatever the rows do, a refusal for good holding it back with everything resting on it.

use std::collections::BTreeSet;

use prodrome_data::event::{Envelope, Hash, canonical_envelope, seal_hash};
use prodrome_data::genesis::mk_genesis;
use prodrome_data::literal::Datetime;
use prodrome_store::store::{MemoryStore, Replica as _};
use proptest::prelude::*;

use suzatary_base::conversation_id::ConversationId;
use suzatary_base::topic_target::Target;
use suzatary_lines::secretary::line_form;
use suzatary_store::replica::frontier::Frontier;
use suzatary_store::replica::held::{Node, Said};
use suzatary_store::replica::objects::{Heard, Move, Object, Objects, Policy, frame, unframe};
use suzatary_store::replica::writes::{Answer, Refusal};
use suzatary_store::snapshot::{from_snapshot, snapshot};
use suzatary_store::wire::store::SinceRead;
use suzatary_topics::secretary::topics::reading::{
    AliasEvent, MembershipEvent, MembershipVocabulary,
};
use suzatary_topics::secretary::topics::topic::Topic;

/// The box's store: one genesis, then `n` memberships, each written over the one before.
fn universe(n: u32) -> Vec<Object> {
    let memberships: MemoryStore<MembershipEvent> = MemoryStore::default();
    let aliases: MemoryStore<AliasEvent> = MemoryStore::default();
    begin(&memberships);
    begin(&aliases);
    for i in 0..n {
        let reading = read(&memberships, &aliases);
        let at = Datetime::new(2026, 11, 3, 9, i % 60, 0, 0).expect("an instant");
        let target = Target::Round {
            conversation: ConversationId::new("default").expect("a slug"),
            turn: usize::try_from(i).expect("small"),
        };
        let topic = Topic::new("travel").expect("a topic");
        if let Some(event) = reading.suggestion(&target, &topic, at) {
            memberships.append(event).expect("appended");
        }
    }
    let held = memberships.held().expect("held");
    held.dag
        .nodes()
        .expect("nodes")
        .iter()
        .map(|node| {
            let print = canonical_envelope(held.dag.get(node.name()).expect("held"));
            Object::read::<MembershipEvent>(&MembershipVocabulary::default(), print)
        })
        .collect()
}

fn begin<E: prodrome_data::schema::Schema>(store: &MemoryStore<E>) {
    let genesis: Envelope<E> =
        Envelope::Genesis(mk_genesis("topics", &"0".repeat(32)).expect("a genesis"));
    let print = canonical_envelope(&genesis).into_bytes();
    let name = seal_hash(&genesis);
    store
        .receive(
            [name].into(),
            &|_| Some(print.clone()),
            prodrome_data::husk::Sender::Stranger,
        )
        .expect("begins");
}

fn read(
    memberships: &MemoryStore<MembershipEvent>,
    aliases: &MemoryStore<AliasEvent>,
) -> suzatary_topics::secretary::topics::reading::Reading {
    let m = memberships
        .held()
        .expect("held")
        .dag
        .nodes()
        .expect("nodes");
    let a = aliases.held().expect("held").dag.nodes().expect("nodes");
    suzatary_topics::secretary::topics::reading::of(&m, &a).expect("one genesis")
}

/// The box's answer holding the first `held` objects of `all`.
fn said(all: &[Object], held: usize, epoch: u64, digest: u8) -> Said<Object> {
    let nodes: Vec<Object> = all[..held].to_vec();
    let named: BTreeSet<&Hash> = nodes.iter().flat_map(Node::rests_on).collect();
    let heads = nodes
        .iter()
        .map(|n| *n.name())
        .filter(|n| !named.contains(n))
        .collect();
    let geneses = all[..1].iter().map(|n| *n.name()).collect();
    Said {
        heads,
        geneses,
        epoch,
        nodes,
        since: SinceRead::Known,
        digest: Hash::of_digest([digest; 32]),
        count: u64::try_from(held).expect("small"),
    }
}

/// One step of a replica's history.
#[derive(Debug, Clone)]
enum Op {
    Piece {
        held: usize,
        epoch: u64,
        digest: u8,
        untrusted: bool,
        root: u8,
    },
    Land,
    StartOver,
    Write(usize),
    Answer(usize, u8),
    LetGo(usize),
}

fn op(objects: usize) -> impl Strategy<Value = Op> {
    prop_oneof![
        4 => (1..=objects, 1u64..3, any::<u8>(), any::<bool>(), 0u8..3).prop_map(|(held, epoch, digest, untrusted, root)| Op::Piece { held, epoch, digest, untrusted, root }),
        3 => Just(Op::Land),
        1 => Just(Op::StartOver),
        2 => (0..objects).prop_map(Op::Write),
        2 => (0..objects, 0u8..4).prop_map(|(i, a)| Op::Answer(i, a)),
        1 => (0..objects).prop_map(Op::LetGo),
    ]
}

fn answer(n: u8) -> Answer {
    match n {
        0 => Answer::Taken { epoch: 1 },
        3 => Answer::Taken { epoch: 2 },
        1 => Answer::Refused {
            kind: Refusal::Trust,
            reason: "untrusted".to_owned(),
        },
        _ => Answer::Refused {
            kind: Refusal::Final,
            reason: "no".to_owned(),
        },
    }
}

/// A piece heard leaves its policy the one held, whatever was heard before it.
fn step(replica: &mut Objects, all: &[Object], op: &Op) -> Move {
    match op {
        Op::Piece {
            held,
            epoch,
            digest,
            untrusted,
            root,
        } => {
            let policy = Policy {
                untrusted: untrusted.then(|| "triage".to_owned()).into_iter().collect(),
                root: (*root > 0).then(|| format!("{root:064x}")),
            };
            let moved = replica.piece(
                said(all, *held, *epoch, *digest),
                policy.clone(),
                7 + u64::from(*digest),
            );
            assert_eq!(replica.policy(), Some(&policy));
            moved
        }
        Op::Land => replica.land(),
        Op::StartOver => replica.start_over(),
        Op::Write(i) => replica.write(vec![all[*i].clone()]),
        Op::Answer(i, a) => replica.answered([(*all[*i].name(), answer(*a))]),
        Op::LetGo(i) => replica.let_go(&BTreeSet::from([*all[*i].name()])),
    }
}

proptest! {
    // What the suite affords: 61 s at 20,000 cases, the count `lawsat20000` runs once before an
    // act joins these laws.
    #![proptest_config(ProptestConfig::with_cases(2_048))]

    /// The frames of a history, shuffled and each taken twice, rebuild the replica that made
    /// them, and its snapshot and frames read back to what they printed.
    #[test]
    fn law_the_moves_of_a_store_of_objects_are_joins(
        ops in prop::collection::vec(op(6), 0..24),
        order in any::<u64>(),
    ) {
        let all = universe(5);
        let mut replica = Objects::default();
        let moves: Vec<Move> = ops.iter().map(|o| step(&mut replica, &all, o)).collect();

        let frames: Vec<Vec<u8>> = moves.iter().map(|m| frame(m).expect("prints")).collect();
        for (m, f) in moves.iter().zip(&frames) {
            prop_assert_eq!(&unframe(f).expect("reads"), m);
        }
        let mut shuffled: Vec<&Vec<u8>> = frames.iter().chain(&frames).collect();
        let mut seed = order;
        for i in (1..shuffled.len()).rev() {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            shuffled.swap(i, usize::try_from(seed % (i as u64 + 1)).expect("small"));
        }
        let mut other = Objects::default();
        for f in shuffled {
            other.apply(&unframe(f).expect("reads"));
        }
        prop_assert_eq!(&other, &replica);
        prop_assert_eq!(other.policy(), replica.policy());

        let back: Objects = from_snapshot(&snapshot(&replica).expect("prints")).expect("reads");
        prop_assert_eq!(back.rows(), replica.rows());
        prop_assert_eq!(back.policy(), replica.policy());
        prop_assert_eq!(back.standing(), replica.standing());
        prop_assert_eq!(back.unsent(), replica.unsent());
        prop_assert_eq!(snapshot(&back).expect("prints"), snapshot(&replica).expect("prints"));
    }

    /// Two tabs from one start, each pulling under policies whose root and untrusted actors change,
    /// writing, hearing answers, letting go and starting over in its own order, hold one replica once
    /// each has the other's frames, and so does a load that joins one into the other; in it a write
    /// the box took stands until rows of a later epoch have landed, nobody whom an answer at the latest frontier heard refused is believed,
    /// and the next answer's policy is held as it was said.
    #[test]
    fn law_two_replicas_that_diverge_join_and_a_taken_write_stands_until_the_box_has_spoken_past_it(
        start in prop::collection::vec(op(6), 0..8),
        a in prop::collection::vec(op(6), 0..12),
        b in prop::collection::vec(op(6), 0..12),
        next in op(6),
    ) {
        let all = universe(5);
        let mut left = Objects::default();
        let common: Vec<Move> = start.iter().map(|o| step(&mut left, &all, o)).collect();
        let mut right = Objects::default();
        for m in &common {
            right.apply(m);
        }
        let mut joined = left.clone();
        let from_left: Vec<Move> = a.iter().map(|o| step(&mut left, &all, o)).collect();
        let from_right: Vec<Move> = b.iter().map(|o| step(&mut right, &all, o)).collect();
        joined.join(&right);
        joined.join(&left);
        for m in &from_right {
            left.apply(m);
        }
        for m in &from_left {
            right.apply(m);
        }
        prop_assert_eq!(&left, &right);
        prop_assert_eq!(&joined, &left);
        prop_assert_eq!(left.policy(), right.policy());
        if let Some(policy) = left.policy() {
            let heard: Vec<&Heard> = [&from_left, &from_right, &common]
                .into_iter()
                .flatten()
                .filter_map(|m| match m {
                    Move::Piece { heard, .. } => Some(heard),
                    Move::Rows(_) | Move::StartedOver { .. } | Move::Own(_) => None,
                })
                .collect();
            let latest = heard.iter().map(|h| (h.generation, &h.frontier)).max();
            let refused: BTreeSet<String> = heard
                .iter()
                .filter(|h| Some((h.generation, &h.frontier)) == latest)
                .flat_map(|h| h.policy.untrusted.iter().cloned())
                .collect();
            prop_assert_eq!(&policy.untrusted, &refused);
        }
        step(&mut right, &all, &next);
        let standing: BTreeSet<Hash> = left.standing().iter().map(|o| *o.name()).collect();
        let landed = left.rows().landed().replica();
        let reading = landed.read();
        for own in left.untaken() {
            let settled = matches!(own.answer, Answer::Taken { .. } | Answer::LetGo);
            prop_assert!(!settled, "{} is untaken and answered {:?}", own.node.name(), own.answer);
        }
        for o in &all {
            let taken = [&from_left, &from_right, &common]
                .into_iter()
                .flatten()
                .filter_map(|m| match m {
                    Move::Own(owned) => owned.iter().find(|w| w.node.name() == o.name()),
                    Move::Rows(_) | Move::StartedOver { .. } | Move::Piece { .. } => None,
                })
                .any(|own| matches!(own.answer, Answer::Taken { .. }) && !own.answer.over(landed.epoch()));
            let gone = o.prodrome().is_some_and(|p| reading.gone().contains(p));
            if taken && !gone {
                prop_assert!(standing.contains(o.name()), "{} was taken and is hidden", o.name());
            }
        }
    }
}

/// What a replica wrote is read and posted until the box takes it, through a reset of the rows;
/// a refusal for good holds it back from both, with what rests on it; one until trusted is
/// posted again; an answer only climbs.
#[test]
fn law_what_a_replica_wrote_stands_until_the_box_answers() {
    let all = universe(1);
    let (genesis, added) = (all[0].clone(), all[1].clone());
    assert_eq!(added.rests_on(), [*genesis.name()]);
    let count = |objects: Vec<&Object>| objects.len();

    let mut replica = Objects::default();
    replica.write(vec![genesis.clone(), added.clone()]);
    assert_eq!(count(replica.unsent()), 2);
    assert_eq!(count(replica.standing()), 2);

    replica.piece(said(&all, 1, 1, 1), Policy::default(), 1);
    replica.land();
    assert_eq!(count(replica.unsent()), 1, "the box holds the genesis");
    assert_eq!(count(replica.standing()), 2);
    replica.start_over();
    assert_eq!(
        replica.unsent(),
        [&added],
        "the rows held the genesis, so the box took it; the other it never took"
    );
    assert_eq!(count(replica.standing()), 2);

    let mut replica = Objects::default();
    replica.write(vec![genesis.clone(), added.clone()]);
    replica.answered([(*genesis.name(), answer(1))]);
    assert_eq!(
        count(replica.unsent()),
        2,
        "a refusal until trusted is posted again"
    );
    replica.answered([(*genesis.name(), answer(2))]);
    assert!(replica.unsent().is_empty(), "the second rests on the first");
    assert_eq!(
        count(replica.standing()),
        2,
        "a refused write stands, marked, for the reading to leave out"
    );
    replica.answered([(*genesis.name(), answer(1))]);
    assert_eq!(count(replica.standing()), 2, "an answer only climbs");

    let mut taken = Objects::default();
    taken.write(vec![genesis.clone()]);
    taken.answered([(*genesis.name(), Answer::Taken { epoch: 1 })]);
    assert!(taken.unsent().is_empty());
    assert_eq!(count(taken.standing()), 1);
    assert!(matches!(
        taken.rows().holding().replica().frontier(),
        Frontier::Nothing
    ));
}

/// A frame of the lines' form reads as another form, never misread as a move of objects.
#[test]
fn a_frame_of_another_form_reads_as_one() {
    let lines = line_form::frame(&line_form::LineFrame {
        delta: suzatary_store::replica::pulling::Delta::StartedOver { generation: 1 },
        husked: Vec::new(),
    })
    .expect("prints");
    assert!(matches!(
        unframe::<Object>(&lines),
        Err(suzatary_store::snapshot::NotASnapshot::Form { .. })
    ));
}

/// The box's store in each epoch: before a migration, `before`; after it, the last membership
/// gone and another in its place, so the two share the genesis and the rest.
fn epochs() -> (Vec<Object>, Vec<Object>) {
    let before = universe(4);
    let later = universe(5);
    let mut after: Vec<Object> = before[..before.len() - 1].to_vec();
    after.push(later[later.len() - 1].clone());
    (before, after)
}

const OLD: u64 = 1;
const LATER: u64 = 2;

/// The box's answer at `epoch` sending `sent`, naming the heads of `store`, all it held then.
fn served(store: &[Object], sent: Vec<Object>, epoch: u64) -> Said<Object> {
    let named: BTreeSet<&Hash> = store.iter().flat_map(Node::rests_on).collect();
    Said {
        heads: store
            .iter()
            .map(|n| *n.name())
            .filter(|n| !named.contains(n))
            .collect(),
        geneses: store[..1].iter().map(|n| *n.name()).collect(),
        epoch,
        nodes: sent,
        since: SinceRead::Known,
        digest: Hash::of_digest([u8::try_from(epoch).expect("small"); 32]),
        count: 0,
    }
}

/// What the box answers a replica holding `held`: the objects of `store` not under its heads.
fn lacked(store: &[Object], held: &Objects) -> Vec<Object> {
    let holding = held.rows().holding();
    let reading = holding.replica().read();
    let mut under: BTreeSet<Hash> = BTreeSet::new();
    let mut left: Vec<Hash> = reading.heads().into_iter().collect();
    while let Some(name) = left.pop() {
        if let Some(o) = store.iter().find(|o| o.name() == &name)
            && under.insert(name)
        {
            left.extend(o.rests_on().iter().copied());
        }
    }
    store
        .iter()
        .filter(|o| !under.contains(o.name()))
        .cloned()
        .collect()
}

/// A down-set of `store`, parents first: its first `n` objects, or all of them.
fn down(store: &[Object], n: usize) -> Vec<Object> {
    store[..n.min(store.len())].to_vec()
}

/// What another tab's moves bring: each taken into `device`.
fn took(device: &mut Objects, moves: impl IntoIterator<Item = Move>) {
    for m in moves {
        device.apply(&m);
    }
}

/// Whether the landed row holds only what the box could have sent in its word's epoch.
fn could_have_sent(device: &Objects, before: &[Object], after: &[Object]) -> Result<(), String> {
    let landed = device.rows().landed().replica();
    let names: BTreeSet<&Hash> = landed.nodes().map(Node::name).collect();
    let Some(word) = landed.spoken() else {
        return if names.is_empty() {
            Ok(())
        } else {
            Err("objects held beside no word of the box".to_owned())
        };
    };
    let store = if word.epoch == LATER { after } else { before };
    let served: BTreeSet<&Hash> = store.iter().map(Node::name).collect();
    if let Some(foreign) = names.iter().find(|n| !served.contains(*n)) {
        return Err(format!(
            "a word of epoch {} beside {foreign}, which the box did not hold then",
            word.epoch
        ));
    }
    if landed
        .nodes()
        .any(|o| o.rests_on().iter().any(|p| !names.contains(p)))
    {
        return Err("an object without its parents".to_owned());
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// In whatever order an answer of the old epoch, pieces kept from before and from another
    /// tab, another tab's pull and reset and this tab's pull land, the landed row never holds
    /// the box's later word beside an object the box no longer holds, and a pull ends holding the
    /// box's store whole.
    #[test]
    fn law_the_landed_row_never_holds_a_later_word_beside_an_object_the_box_dropped(
        order in prop::collection::vec((0usize..8, 1usize..6), 1..16),
    ) {
        let (before, after) = epochs();
        let mut device = Objects::default();
        let mut fresh = Objects::default();
        took(&mut device, [fresh.piece(served(&before, before.clone(), OLD), Policy::default(), 1), fresh.land()]);
        let pull = |device: &mut Objects| {
            if device.rows().overtaken(LATER) {
                device.start_over();
            }
            let sent = lacked(&after, device);
            device.piece(served(&after, sent, LATER), Policy::default(), 9);
            device.land();
        };
        let mut steps: Vec<usize> = Vec::new();
        for (step, n) in order.iter().copied().chain([(7, 1)]) {
            steps.push(step);
            let mut fresh = Objects::default();
            match step {
                0 => took(&mut device, [fresh.piece(served(&before, down(&before, n), OLD), Policy::default(), 2), fresh.land()]),
                1 => took(&mut device, [fresh.piece(served(&before, vec![before[before.len() - 1].clone()], OLD), Policy::default(), 3)]),
                2 => {
                    let mut other = device.clone();
                    if other.rows().overtaken(LATER) {
                        device.apply(&other.start_over());
                    }
                    let sent = lacked(&after, &other);
                    device.apply(&other.piece(served(&after, down(&sent, n), LATER), Policy::default(), 4));
                }
                3 => {
                    if device.rows().landed().replica().spoken().is_some_and(|w| w.epoch == OLD) {
                        took(&mut device, [fresh.piece(served(&after, vec![after[after.len() - 1].clone()], LATER), Policy::default(), 4)]);
                    }
                }
                4 => took(&mut device, [fresh.piece(served(&after, after.clone(), LATER), Policy::default(), 5), fresh.land()]),
                5 => took(&mut device, [fresh.piece(served(&before, before.clone(), OLD), Policy::default(), 6), fresh.land()]),
                6 => {
                    let mut other = device.clone();
                    device.apply(&other.start_over());
                }
                _ => pull(&mut device),
            }
            prop_assert_eq!(could_have_sent(&device, &before, &after), Ok(()), "after {:?}", steps);
        }
        let landed: BTreeSet<Hash> = device.rows().landed().replica().nodes().map(|o| *o.name()).collect();
        let whole: BTreeSet<Hash> = after.iter().map(|o| *o.name()).collect();
        prop_assert_eq!(landed, whole, "after {:?}", steps);
    }
}

/// A topic store's objects, parents first: a genesis, then `n` writes of the owner's, each
/// putting a topic on one of three rounds or taking it off, so writes to one round rest on each
/// other and writes to another do not.
fn written(n: usize) -> Vec<Object> {
    let memberships: MemoryStore<MembershipEvent> = MemoryStore::default();
    let aliases: MemoryStore<AliasEvent> = MemoryStore::default();
    begin(&memberships);
    begin(&aliases);
    let owner = suzatary_topics::secretary::topics::provenance::Owner::new(
        prodrome_data::event::Actor::new("ada").expect("an actor"),
    )
    .expect("not the secretary");
    let topic = Topic::new("travel").expect("a topic");
    for i in 0..n {
        let reading = read(&memberships, &aliases);
        let at = Datetime::new(2026, 11, 3, 10, u32::try_from(i).expect("small"), 0, 0)
            .expect("an instant");
        let target = Target::Round {
            conversation: ConversationId::new("default").expect("a slug"),
            turn: i % 3,
        };
        let events = if reading.tags(&target).contains(&topic) {
            reading.remove(&target, &topic, at, &owner)
        } else {
            reading
                .add(&target, &topic, at, &owner)
                .into_iter()
                .collect()
        };
        for event in events {
            memberships.append(event).expect("appended");
        }
    }
    let held = memberships.held().expect("held");
    held.dag
        .linearise()
        .expect("a closed set linearises")
        .iter()
        .map(|name| {
            let print = canonical_envelope(held.dag.get(name).expect("held"));
            Object::read::<MembershipEvent>(&MembershipVocabulary::default(), print)
        })
        .collect()
}

/// Of two writes the box has not taken, a later epoch strands the one over the object it dropped
/// and leaves the other, which is why only a stranded write is let go: one let go is sent again only
/// when it is written again.
#[test]
fn a_later_epoch_strands_only_the_writes_over_what_it_dropped() {
    let store = written(6);
    let genesis = *store[0].name();
    let (box_held, own): (Vec<Object>, Vec<Object>) = store
        .into_iter()
        .partition(|o| o.rests_on().iter().all(|p| *p == genesis));
    let dropped = *box_held.last().expect("a write").name();
    let after: Vec<Object> = box_held[..box_held.len() - 1].to_vec();
    let mut tab = Objects::default();
    tab.piece(
        served(&box_held, box_held.clone(), OLD),
        Policy::default(),
        1,
    );
    tab.land();
    let written = tab.writing(own.clone());
    tab.apply(&written);
    assert_eq!(
        tab.stranded(),
        Vec::<&Object>::new(),
        "the box holds what each rests on"
    );

    tab.start_over();
    tab.piece(served(&after, after.clone(), LATER), Policy::default(), 2);
    tab.land();
    let over: BTreeSet<Hash> = own
        .iter()
        .filter(|o| o.rests_on().contains(&dropped))
        .map(|o| *o.name())
        .collect();
    let stranded: BTreeSet<Hash> = tab.stranded().into_iter().map(|o| *o.name()).collect();
    assert!(!over.is_empty() && over.len() < own.len());
    assert_eq!(stranded, over);

    tab.apply(&tab.letting_go(&stranded));
    let unsent: BTreeSet<Hash> = tab.unsent().into_iter().map(|o| *o.name()).collect();
    let rest: BTreeSet<Hash> = own
        .iter()
        .map(|o| *o.name())
        .filter(|n| !over.contains(n))
        .collect();
    assert_eq!(unsent, rest);

    let written = tab.writing(own.clone());
    tab.apply(&written);
    let again: BTreeSet<Hash> = tab.unsent().into_iter().map(|o| *o.name()).collect();
    assert_eq!(again, own.iter().map(|o| *o.name()).collect());
}

/// `refused` and everything among `own` resting on one of them.
fn resting_on<'o>(own: &'o [Object], refused: &BTreeSet<Hash>) -> BTreeSet<&'o Hash> {
    let mut out: BTreeSet<&Hash> = own
        .iter()
        .map(Node::name)
        .filter(|n| refused.contains(*n))
        .collect();
    loop {
        let more: Vec<&Hash> = own
            .iter()
            .filter(|o| !out.contains(o.name()) && o.rests_on().iter().any(|p| out.contains(p)))
            .map(Node::name)
            .collect();
        if more.is_empty() {
            return out;
        }
        out.extend(more);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// THE REFUSAL AT THE JOIN. For a replica of a topic store holding the box's first `held`
    /// objects in its landed row and its own later writes, and any set F of those writes the
    /// asks store refuses, the replica's standing objects (the row's joined with the writes')
    /// still hold F, which the Prodrome's reading leaves out with what rests on it.
    /// A refusal of another store's object, or of an object the replica did not write, moves
    /// nothing, and the replica's refusals name everything taken back, F and what rests on it, so
    /// no write goes unsaid. The writes alone, with prodromes the rows no longer hold, are
    /// `app/store/tests/writes.rs`.
    #[test]
    fn law_a_refusal_in_the_asks_is_told_and_the_write_stands_marked(
        n in 1usize..9,
        held in 1usize..10,
        refusing in prop::collection::vec(any::<bool>(), 9),
        noise in any::<bool>(),
    ) {
        use suzatary_stores::stores::Kind;
        let all = written(n);
        let held = held.min(all.len());
        let own: Vec<Object> = all[held..].to_vec();
        let f: BTreeSet<Hash> = own
            .iter()
            .zip(&refusing)
            .filter(|(_, r)| **r)
            .map(|(o, _)| *o.name())
            .collect();

        let asks: MemoryStore<suzatary_stores::asks::AskEvent> = MemoryStore::default();
        begin(&asks);
        let at = Datetime::new(2026, 11, 3, 11, 0, 0, 0).expect("an instant");
        let refuse = |name: &Hash, store: Kind| {
            asks.append(suzatary_stores::asks::AskEvent::from(suzatary_store::receipt::refused(
                *name,
                at,
                suzatary_stores::asks::keeper(),
                (store, suzatary_store::receipt::Grounds::Final),
                "rests on what this box does not hold".to_owned(),
            )))
            .expect("appended");
        };
        for name in &f {
            refuse(name, Kind::Topics);
        }
        if noise {
            refuse(&Hash::new("e".repeat(64)).expect("a name"), Kind::Topics);
            if let Some(o) = own.first() {
                refuse(o.name(), Kind::TopicAliases);
            }
        }
        let recorded = asks.held().expect("held");
        let refusals = suzatary_stores::asks::refusals(recorded.dag.objects(), &Kind::Topics);

        let landed = |own: Vec<Object>| {
            let mut replica = Objects::default();
            replica.piece(said(&all, held, 1, 1), Policy::default(), 1);
            replica.land();
            replica.write(own);
            replica
        };
        let mut refused = landed(own.clone());
        refused.refused(refusals);
        let gone = resting_on(&own, &f);
        let never = landed(own.iter().filter(|o| !gone.contains(o.name())).cloned().collect());

        let names = |r: &Objects| -> BTreeSet<Hash> { r.standing().iter().map(|o| *o.name()).collect() };
        let joined: BTreeSet<Hash> = all[..held].iter().chain(&own).map(|o| *o.name()).collect();
        prop_assert_eq!(names(&refused), joined, "the landed row stands whole beside every write, refused or not");
        prop_assert!(names(&never).is_subset(&names(&refused)));
        let told: BTreeSet<Hash> = refused.refusals().iter().map(|(o, _, _)| *o.name()).collect();
        prop_assert_eq!(told, gone.iter().map(|n| *(*n)).collect::<BTreeSet<Hash>>(), "every write taken back is said, F and what rests on it");
    }
}

/// Each event of the asks store as stored, written out by hand: no change of code may move a byte,
/// and each line reads back to the line that printed it.
#[test]
fn every_ask_event_prints_as_stored() {
    use prodrome_data::event::{canonical, parse_event};
    use suzatary_stores::asks::{AskEvent, AskVocabulary};
    for line in include_str!("ask_events.golden").lines() {
        let event = parse_event::<AskEvent>(&AskVocabulary, line).unwrap_or_else(|failed| {
            panic!("{line}: {failed}");
        });
        assert_eq!(canonical(&event), line);
    }
}
