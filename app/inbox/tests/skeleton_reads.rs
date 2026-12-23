//! LAZYSYNC §5 over the inbox: a device holding a skeleton and some of its content answers what
//! the box's whole pull would answer at the same skeleton, or says what it waits for.

use std::collections::BTreeSet;

use prodrome_dag::dag::Dag;
use prodrome_data::event::{Actor, Envelope, Hash, canonical_envelope, mk_sealed, seal_hash};
use prodrome_data::fold::Order as _;
use prodrome_data::literal::Datetime;
use proptest::prelude::*;
use suzatary_inbox::drawn;
use suzatary_inbox::secretary::inbox::{Asked, Fold, ProposalId};
use suzatary_inbox::secretary::inbox_event::{InboxEvent, InboxVocabulary, Said};
use suzatary_inbox::secretary::inbox_replica::{self, Standing};
use suzatary_inbox::secretary::phase::Phase;
use suzatary_inbox::secretary::proposal::{Draft, Proposal};
use suzatary_inbox::secretary::responded::Responded;
use suzatary_inbox::wire::skeleton::{InboxHeader, inbox_node};
use suzatary_skeleton::node::Parts;
use suzatary_skeleton::prints::Prints;
use suzatary_skeleton::replica::{Answer, Skeleton};
use suzatary_skeleton::wire::{Frontier, Heads, SinceRead};

const PROPOSALS: u32 = 3;

fn at(minute: u32) -> Datetime {
    Datetime::new(2026, 9, 28, 9, minute, 0, 0).expect("an instant")
}

/// The asking of the `of`th proposal: its own email, so its own name.
fn an_asking(of: u32) -> Asked {
    let asked = drawn::asked();
    let Proposal::Email(draft) = asked.proposal else {
        unreachable!("the drawn asking is an email")
    };
    Asked {
        proposal: Proposal::Email(Draft {
            subject: format!("Thursday {of}"),
            ..draft
        }),
        ..asked
    }
}

/// One event of the store: an asking of proposal `of`, or a response to it.
#[derive(Debug, Clone)]
enum Act {
    Asks,
    Responds(Responded),
}

fn store() -> impl Strategy<Value = Vec<(u32, Act, usize)>> {
    prop::collection::vec(
        (
            0..PROPOSALS,
            prop_oneof![Just(Act::Asks), drawn::a_response().prop_map(Act::Responds)],
            any::<usize>(),
        ),
        1..14,
    )
}

/// The objects of the store, parents first. A response rests on an object already made, and is
/// kept only where the store would take it: no lower than any response of its proposal beneath
/// it, on its floor where it has one. An asking is kept once.
fn objects(acts: &[(u32, Act, usize)]) -> Vec<(Hash, Envelope<InboxEvent>)> {
    let actor = Actor::new("assistant").expect("an actor");
    let mut made: Vec<(Hash, Envelope<InboxEvent>)> = Vec::new();
    // The responses at or beneath each object: its proposal and phase.
    let mut beneath: Vec<Vec<(ProposalId, Phase)>> = Vec::new();
    let mut asked_already = BTreeSet::new();
    for (of, act, pick) in acts {
        let asked = an_asking(*of);
        let proposal = ProposalId::of(&asked, at(*of));
        let parent = (!made.is_empty()).then(|| pick % made.len());
        let below = parent.map_or_else(Vec::new, |at| beneath[at].clone());
        let (said, below) = match act {
            Act::Asks if asked_already.insert(proposal.clone()) => {
                (Said::Asked(Box::new(asked)), below)
            }
            Act::Asks => continue,
            Act::Responds(responded) => {
                let phase = responded.phase();
                let reading: Vec<Phase> = below
                    .iter()
                    .filter(|(of, _)| *of == proposal)
                    .map(|(_, phase)| *phase)
                    .collect();
                if !reading.iter().all(|old| old.le(&phase)) || !phase.stands_on(&reading) {
                    continue;
                }
                let mut below = below;
                below.push((proposal.clone(), phase));
                (Said::Responded(responded.clone()), below)
            }
        };
        let event = InboxEvent {
            proposal,
            at: at(*of),
            actor: actor.clone(),
            said,
        };
        let object = mk_sealed(parent.map(|at| made[at].0), event);
        let name = seal_hash(&object);
        if made.iter().all(|(held, _)| *held != name) {
            made.push((name, object));
            beneath.push(below);
        }
    }
    made
}

/// The skeleton a device heard and the literals it holds.
struct Device {
    skeleton: Skeleton<InboxHeader>,
    prints: Prints,
}

impl Device {
    fn standing(&self) -> Standing<'_> {
        inbox_replica::standing(&self.skeleton.landed(), &self.prints)
    }

    fn open(&self) -> BTreeSet<String> {
        inbox_replica::open(&self.skeleton.landed())
    }
}

/// The device that heard the box's whole skeleton, holding the literals `held` says.
fn device(objects: &[(Hash, Envelope<InboxEvent>)], held: &[bool]) -> Device {
    let named: BTreeSet<Hash> = objects
        .iter()
        .flat_map(|(_, o)| prodrome_data::event::parents_of(o).clone())
        .collect();
    let heads = objects
        .iter()
        .map(|(name, _)| name)
        .filter(|name| !named.contains(name))
        .map(|name| name.to_hex())
        .collect();
    let nodes: Vec<Parts<InboxHeader>> = objects
        .iter()
        .map(|(name, object)| {
            let node = inbox_node(name, object, canonical_envelope(object).len());
            Parts {
                hash: node.hash,
                parents: node.parents,
                size: node.size,
                header: node.header,
            }
        })
        .collect();
    let mut replica = Device {
        skeleton: Skeleton::default(),
        prints: Prints::default(),
    };
    replica
        .skeleton
        .piece(
            Answer {
                heads: Heads::These { heads },
                geneses: Vec::new(),
                epoch: 1,
                nodes,
                since: SinceRead::Unknown,
                frontier: Frontier {
                    digest: "a".repeat(64),
                    count: objects.len(),
                },
            },
            0,
        )
        .expect("an answer");
    replica.skeleton.land();
    let literals = objects
        .iter()
        .zip(held.iter().cycle())
        .filter(|(_, held)| **held)
        .map(|((name, object), _)| (*name, canonical_envelope(object)));
    replica.prints.hold(literals, &BTreeSet::new());
    replica
}

/// What a fold reads of the literals: the fold of the box's pull.
fn fold(literals: &[(&Hash, &str)]) -> Fold {
    let objects: Vec<(Hash, Envelope<InboxEvent>)> = literals
        .iter()
        .map(|(name, literal)| {
            (
                *(*name),
                prodrome_data::event::parse_envelope::<InboxEvent>(&InboxVocabulary, literal)
                    .expect("a print the box made"),
            )
        })
        .collect();
    Fold::of(
        &Dag::from_iter(objects)
            .nodes()
            .expect("closed under parents"),
    )
}

proptest! {
    /// A reading over the skeleton and some content is the whole pull's reading, or names the
    /// content it waits for, and it waits for exactly what is not held.
    #[test]
    fn a_reading_is_the_whole_pulls_or_fetching(
        acts in store(),
        held in prop::collection::vec(any::<bool>(), 1..8),
    ) {
        let objects = objects(&acts);
        let everything = device(&objects, &[true]);
        let Standing::Whole(whole) = everything.standing() else {
            return Err(TestCaseError::fail("a device holding every literal waits for none"));
        };
        let whole_fold = fold(&whole);
        let partial = device(&objects, &held);
        let held_names: BTreeSet<&Hash> = partial.prints.names().collect();
        match partial.standing() {
            Standing::Whole(read) => {
                prop_assert_eq!(&read, &whole);
                prop_assert_eq!(fold(&read), whole_fold);
            }
            Standing::Fetching(lacking) => {
                let waits: BTreeSet<String> = lacking.iter().map(|n| suzatary_store::replica::held::Node::name(*n).to_hex()).collect();
                let unheld: BTreeSet<String> = whole
                    .iter()
                    .map(|(name, _)| *name)
                    .filter(|name| !held_names.contains(name))
                    .map(|name| name.to_hex())
                    .collect();
                prop_assert!(!waits.is_empty());
                prop_assert_eq!(waits, unheld);
            }
        }
    }

    /// The headers alone name every proposal that waits on the owner. They name a failed look too,
    /// since a header holds no act.
    #[test]
    fn the_headers_name_every_proposal_the_fold_says_is_open(acts in store()) {
        let objects = objects(&acts);
        let replica = device(&objects, &[true]);
        let Standing::Whole(whole) = replica.standing() else {
            return Err(TestCaseError::fail("a device holding every literal waits for none"));
        };
        let by_fold: BTreeSet<String> = fold(&whole)
            .objects()
            .filter(|object| object.reading.open())
            .map(|object| object.id.to_string())
            .collect();
        prop_assert!(by_fold.is_subset(&replica.open()));
    }
}
