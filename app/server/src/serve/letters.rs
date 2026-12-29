//! The Inbox as a page of the shared state asks for it, at `/api/stores/inbox/letters`.
//!
//! The store on disk is the Inbox, and its door judges each tap. The [`Office`] here is a copy in memory that follows
//! the disk and speaks the library's language. It judges nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use axum::Json;
use axum::http::StatusCode;
use prodrome_dag::sign::Secret;
use prodrome_data::event::{
    Actor, Envelope, Hash, canonical_envelope, parents_of, parse_envelope, seal_hash,
};
use prodrome_data::genesis::Genesis;
use prodrome_data::sign::PublicKey;
use prodrome_store::store::frontier::Since;
use prosopon_store::office::{Elsewhere, Office, Record};
use prosopon_store::proof::{Keys, Signed, Writer, added, signed_by};
use prosopon_store::run::Run;
use prosopon_store::server::Stored;
use prosopon_store::tells::Sent;
use suzatary_api::routes;
use suzatary_base::capability::Entropy;
use suzatary_base::refusal::Refusal;
use suzatary_base::writer::Writer::Assistant;
use suzatary_inbox::secretary::inbox_event::{InboxEvent, InboxVocabulary, Said};
use suzatary_io_local::texts::SystemEntropy;
use suzatary_signatures::signatures::{self, BoxKeys, Trusting, Unadmitted};
use suzatary_signatures::wire::signatures::RefusalKind;
use suzatary_store::store::{Doc, Graph, Reads as _, StoreError};
use suzatary_stores::asks;
use suzatary_stores::stores::Kind;
use suzatary_taps::Taps;
use viewtree::replica::Needs;

use super::body::Body;
use super::call::Call;
use super::guard::{Poster, Reader};
use super::{Chained, State, locks, stores};

/// The snapshots that the box made for its pages, so that a letter does not name every write that nothing rests on.
/// They are not in the store on disk, where a snapshot of the box vouches for what is beneath it.
pub trait Covers: Doc<(), Vec<String>> + Send {}

impl<D: Doc<(), Vec<String>> + Send> Covers for D {}

/// What the box tells its pages from.
pub(crate) struct Letters {
    /// Made again from the disk after a start and after a fault.
    mirror: Mutex<Option<Mirror>>,
    covers: Box<dyn Covers>,
}

impl Letters {
    pub(crate) fn telling(covers: impl Covers + 'static) -> Self {
        Self {
            mirror: Mutex::default(),
            covers: Box::new(covers),
        }
    }
}

struct Mirror {
    genesis: Genesis,
    office: Office<Taps, Signed, Elsewhere>,
    /// The objects of the disk that it has.
    has: BTreeSet<Hash>,
    keys: BTreeSet<(Actor, PublicKey)>,
}

impl Body for Sent {
    const CAP: usize = routes::MAX_POSTED_BYTES;

    type Wire = Self;

    fn parse(sent: Self, _: &State) -> Result<Self, Refusal> {
        Ok(sent)
    }
}

/// `POST /api/stores/inbox/letters`: what the box itself once wrote goes back to a disk that lost it, the taps of the
/// letter go to the store's door, and the answer is what the store has after that. It is `202` where a tap waits until
/// the box trusts its device.
pub(crate) fn exchange(
    call: &Call<Poster, (), Sent>,
) -> Result<(StatusCode, Json<Stored>), Refusal> {
    let state = &call.state;
    let chains = state.keeping();
    let root = &call.chain.policy.root;
    returned(state, &call.body, root)?;
    let disk = state.first.caps.secretary.inbox.graph()?;
    let (taps, relayed) = parted(&call.body, &disk, &call.guard.0, &trusting(state, root)?);
    let mut status = StatusCode::OK;
    if !taps.is_empty() {
        let writer = routes::Writer {
            actor: &call.guard.0,
            chains: &chains,
            root,
        };
        let posted = routes::Posted {
            objects: &taps,
            since: &Since::Nothing,
        };
        let receipt = stores::take_taps(state, writer, &posted)?;
        let mut kinds = receipt.refused.iter().map(|refused| refused.kind);
        if kinds.any(|kind| kind == RefusalKind::Trust) {
            status = StatusCode::ACCEPTED;
        }
    }
    let relayed = Record {
        prints: relayed,
        refused: refusals(state)?,
    };
    let told = tell(&call.chain, state, &relayed, |office| {
        office.answer(&call.body)
    })?;
    Ok((status, told))
}

/// `GET /api/stores/inbox/letters`: all that the box tells a page that has nothing yet.
pub(crate) fn opening(call: &Call<Reader, (), ()>) -> Result<Json<Stored>, Refusal> {
    tell(&call.chain, &call.state, &Record::default(), |office| {
        office.frame(&Needs::everything())
    })
}

/// The words of each tap that the box took and could not perform, which it keeps in its asks.
fn refusals(state: &State) -> Result<BTreeMap<String, String>, Refusal> {
    let objects = state.asks.objects()?;
    let refused = asks::refusals(
        objects.iter().map(|(name, object)| (name, object)),
        &Kind::Inbox,
    );
    Ok(refused
        .into_iter()
        .map(|(name, (_, words))| (name.to_hex(), words))
        .collect())
}

fn trusting(state: &State, root: &PublicKey) -> Result<Trusting, Refusal> {
    Trusting::held(&state.keeping(), root)
        .map_err(|unread| signatures::refused(&Unadmitted::Unread(unread)))
}

/// What `says` answers of the store as it is on disk by now, with what a page `relayed`.
fn tell(
    chain: &Chained,
    state: &State,
    relayed: &Record,
    says: impl FnOnce(&Office<Taps, Signed, Elsewhere>) -> Result<Stored, String>,
) -> Result<Json<Stored>, Refusal> {
    let Some(signer) = state.keys.as_deref() else {
        return Err(Refusal::internal(NO_KEY));
    };
    let keys = trusting(state, &chain.policy.root)?.keys();

    let mut held = locks::held(&state.letters.mirror);
    // Read under the lock, so the mirror never goes back to an older reading.
    let graph = state.first.caps.secretary.inbox.graph()?;
    let covers = &state.letters.covers;
    let mut mirror = match held.take().filter(|mirror| mirror.is_of(&graph)) {
        Some(mirror) => mirror,
        None => Mirror::begun(&graph, signer, covers.get(&())?.unwrap_or_default())?,
    };
    mirror.follow(&graph, &keys, signer)?;
    mirror.restore(relayed)?;
    let made = mirror.covered()?;
    if !made.is_empty() {
        let mut kept = covers.get(&())?.unwrap_or_default();
        kept.extend(made);
        covers.set(&(), &kept)?;
    }
    let answer = says(&mirror.office).map_err(broken)?;
    *held = Some(mirror);
    Ok(Json(answer))
}

/// Puts back on the disk what a store put back from an older copy lacks and the box once had: each write that the box's
/// own key signed, and all that such a write rests on. Only the box makes that signature, so no page adds a write here. A
/// tap at the terminal has it too, so a tap comes back only beneath a write that answers it: the door still judges each
/// tap that waits.
fn returned(state: &State, sent: &Sent, root: &PublicKey) -> Result<(), Refusal> {
    let read: BTreeMap<Hash, (Envelope<InboxEvent>, &String)> = sent
        .prints()
        .iter()
        .filter_map(|print| {
            let object = parse_envelope::<InboxEvent>(&InboxVocabulary, print).ok()?;
            Some((seal_hash(&object), (object, print)))
        })
        .collect();
    let signed = |by_box: bool| {
        read.iter()
            .filter_map(move |(name, (object, print))| match object {
                Envelope::Signed(proof) if (proof.key == *root) == by_box => {
                    Some((name, proof, *print))
                }
                Envelope::Signed(_)
                | Envelope::Sealed { .. }
                | Envelope::Woven { .. }
                | Envelope::Genesis(_)
                | Envelope::Change(_)
                | Envelope::Snapshot(_)
                | Envelope::KeyAdded(_)
                | Envelope::KeyRevoked(_) => None,
            })
    };
    let inbox = state.first.caps.secretary.inbox;
    let graph = inbox.graph()?;
    let lacks = |name: &Hash| graph.dag().get(name).is_none();

    let taps = |name: &Hash| {
        let event = read.get(name).and_then(|(object, _)| object.event());
        event.is_some_and(|event| matches!(event.said, Said::Tapped(_)))
    };

    let mut vouched = BTreeSet::new();
    let mut beneath: Vec<Hash> = signed(true)
        .filter(|(_, proof, _)| proof.verifies() && !taps(&proof.object))
        .map(|(_, proof, _)| proof.object)
        .collect();
    while let Some(name) = beneath.pop() {
        if let Some((object, _)) = read.get(&name)
            && lacks(&name)
            && vouched.insert(name)
        {
            beneath.extend(parents_of(object));
        }
    }
    // The box's key objects and snapshots are vouched for too, and no disk holds those.
    let writes: BTreeMap<Hash, String> = vouched
        .iter()
        .filter_map(|name| {
            let (object, print) = &read[name];
            object.event().map(|_| (*name, (*print).clone()))
        })
        .collect();
    let signatures = signed(false)
        .filter(|(_, proof, _)| writes.contains_key(&proof.object) && proof.verifies())
        .map(|(name, _, print)| (*name, print.clone()));
    let back: Vec<(Hash, String)> = signatures.chain(writes.clone()).collect();
    if !back.is_empty() {
        let _held = inbox.locked()?;
        inbox.accept(&back)?;
        state.tapped();
    }
    Ok(())
}

/// The writes of a letter that are new to the disk, each with its signature, and the rest: what the disk has, and what
/// a page only relays or made for its own letters. The box says who signs for whom, and a snapshot is no answer to a
/// card, so the store on disk never gets those.
///
/// A tap that a trusted device of another person signed is in neither: that device brings it, and the box would refuse
/// it from `poster` for good.
fn parted(
    sent: &Sent,
    disk: &Graph<InboxEvent>,
    poster: &Actor,
    trusting: &Trusting,
) -> (Vec<String>, Vec<String>) {
    let read = |print: &String| parse_envelope::<InboxEvent>(&InboxVocabulary, print);
    let named = |print: &String| Hash::of_bytes(print.as_bytes());
    let writes: BTreeMap<Hash, Actor> = sent
        .prints()
        .iter()
        .filter_map(|print| Some((named(print), read(print).ok()?.event()?.actor.clone())))
        .filter(|(name, _)| disk.dag().get(name).is_none())
        .collect();
    let theirs: BTreeSet<Hash> = sent
        .prints()
        .iter()
        .filter_map(|print| match read(print) {
            Ok(Envelope::Signed(proof)) => {
                let actor = writes.get(&proof.object)?;
                (actor != poster && trusting.admits(actor, &proof).is_ok()).then_some(proof.object)
            }
            Ok(_) | Err(_) => None,
        })
        .collect();
    let of = |print: &String| match read(print) {
        Ok(Envelope::Signed(proof)) => proof.object,
        Ok(_) | Err(_) => named(print),
    };
    sent.prints()
        .iter()
        .filter(|print| !theirs.contains(&of(print)))
        .cloned()
        // The door names what it cannot read.
        .partition(|print| read(print).is_err() || writes.contains_key(&of(print)))
}

const NO_KEY: &str = "this box has no key of its own, so it cannot say who answered a card: \
                      `suzatary doctor` names the secret that is missing";

fn broken(why: String) -> Refusal {
    StoreError::unreadable(Kind::Inbox.name(), why).into()
}

impl Mirror {
    fn begun(
        graph: &Graph<InboxEvent>,
        signer: &BoxKeys,
        covers: Vec<String>,
    ) -> Result<Self, Refusal> {
        let mut begins = graph
            .geneses()
            .iter()
            .filter_map(|name| graph.dag().get(name));
        let (Some(Envelope::Genesis(genesis)), None) = (begins.next(), begins.next()) else {
            return Err(broken("it does not have one beginning".to_owned()));
        };
        let mut run = [0; 32];
        SystemEntropy.fill(&mut run).map_err(broken)?;
        let root = signer.root();
        let writer = Writer {
            run: Run::from(run),
            actor: Actor::new(Assistant.actor()).map_err(|why| broken(why.to_string()))?,
            key: Keys {
                key: Secret::clone(root),
                root: root.public(),
                roots: BTreeSet::new(),
            },
            epoch: 0,
        };
        let record = Record {
            prints: covers,
            refused: BTreeMap::new(),
        };
        let office = Office::over(&InboxVocabulary, writer, genesis, &record).map_err(broken)?;
        Ok(Self {
            genesis: genesis.clone(),
            office,
            has: BTreeSet::new(),
            keys: BTreeSet::new(),
        })
    }

    /// Whether `graph` still has all it was made from. A store put back from an older copy has not: the pages then hear
    /// from another run, and each says again what the store lacks.
    fn is_of(&self, graph: &Graph<InboxEvent>) -> bool {
        self.has.iter().all(|name| graph.dag().get(name).is_some())
    }

    fn restore(&mut self, record: &Record) -> Result<(), Refusal> {
        self.office.restore(record).map_err(broken)
    }

    /// What the box writes to cover the tips of the history, where they are many. A page names every tip in each letter.
    fn covered(&mut self) -> Result<Vec<String>, Refusal> {
        let before: BTreeSet<String> = self.office.record().prints.into_iter().collect();
        self.office.cover().map_err(broken)?;
        let mut made = self.office.record().prints;
        made.retain(|print| !before.contains(print));
        Ok(made)
    }

    /// Takes what is new on the disk. A write there with no signature of a known key is one that the box made, so the
    /// box signs it here for the pages.
    fn follow(
        &mut self,
        graph: &Graph<InboxEvent>,
        keys: &BTreeSet<(Actor, PublicKey)>,
        signer: &BoxKeys,
    ) -> Result<(), Refusal> {
        let new: Vec<(Hash, Envelope<InboxEvent>)> = graph
            .objects()
            .filter(|(name, _)| !self.has.contains(name))
            .map(|(name, object)| (*name, object.clone()))
            .collect();
        let proven: BTreeSet<(Hash, &PublicKey)> = new
            .iter()
            .filter_map(|(_, object)| match object {
                Envelope::Signed(proof) => Some((proof.object, &proof.key)),
                Envelope::Sealed { .. }
                | Envelope::Woven { .. }
                | Envelope::Genesis(_)
                | Envelope::Change(_)
                | Envelope::Snapshot(_)
                | Envelope::KeyAdded(_)
                | Envelope::KeyRevoked(_) => None,
            })
            .collect();
        let (root, of_root) = (signer.root(), signer.root().public());
        let boxes = new.iter().filter(|(name, object)| {
            object.event().is_some_and(|event| {
                let signs = |(of, key): &&(Actor, PublicKey)| {
                    *of == event.actor && proven.contains(&(*name, key))
                };
                !keys.iter().any(|key| signs(&key))
            })
        });
        let boxes: Vec<Envelope<InboxEvent>> = boxes.map(|(_, object)| object.clone()).collect();
        let speaks = boxes
            .iter()
            .filter_map(|object| Some((object.event()?.actor.clone(), of_root.clone())));
        let keys: BTreeSet<_> = keys.iter().cloned().chain(speaks).collect();
        let fresh: Vec<_> = keys.difference(&self.keys).cloned().collect();
        let prints = signed_by(root, added(&self.genesis, &fresh))
            .iter()
            .chain(new.iter().map(|(_, object)| object))
            .chain(&signed_by(root, boxes))
            .map(canonical_envelope)
            .collect();
        self.restore(&Record {
            prints,
            refused: BTreeMap::new(),
        })?;
        self.has.extend(new.into_iter().map(|(name, _)| name));
        self.keys.extend(fresh);
        Ok(())
    }
}
