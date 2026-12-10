//! The node of the rows of a tab's store of objects: a whole object, or a skeleton node whose
//! literal is held beside it. A store is generic over it (`object_rows::Store`).

use std::collections::BTreeSet;

use prodrome_data::event::Hash;
use serde::de::DeserializeOwned;
use suzatary_inbox::secretary::inbox_event::InboxEvent;
use suzatary_inbox::secretary::inbox_replica;
use suzatary_inbox::wire::skeleton::{InboxHeader, InboxSkeleton};
use suzatary_lines::secretary::object_stores;
use suzatary_lines::wire::lines::ObjectsPayload;
use suzatary_signatures::chain_skeleton::{self, ChainHeader, ChainSkeleton};
use suzatary_skeleton::prints::Prints;
use suzatary_skeleton::replica::{self, Skeletal};
use suzatary_skeleton::wire::Heads;
use suzatary_store::replica::held::{Node as _, Said};
use suzatary_store::replica::objects::{Object, Policy, Printed};
use suzatary_store::replica::pull::Settles;
use suzatary_store::replica::pulled::Piece;

use crate::Event;
use crate::object_rows::Opened;

/// An object a reading lacks the literal of, and the bytes of it.
pub(crate) struct Lack<'r> {
    pub(crate) hash: &'r Hash,
    pub(crate) size: usize,
}

/// The literals a reading is made of, or the nodes whose literal is not held.
pub(crate) type Literals<'r, N> = Result<Vec<(&'r Hash, &'r str)>, Vec<&'r N>>;

/// What a store's pull needs of the node of its rows.
pub(crate) trait Rows<E: Opened>: Printed {
    /// The box's answer to a pull, as its route serves it.
    type Answer: DeserializeOwned;

    /// Whether the store runs work of its own around each landing.
    const SETTLES: Settles = Settles::Never;

    /// The answer in `text`, read once: what a pull reads of it beside what the replica takes.
    ///
    /// # Errors
    /// `text` is no answer of this route.
    fn piece(text: &str) -> Result<Piece<Self::Answer>, String>;

    /// What the replica takes of `answer`, and the policy the box read it under. `held` is the
    /// heads of the replica, which an answer that names none means.
    ///
    /// # Errors
    /// A name in the answer is no name.
    fn said(
        schema: &E::Vocabulary,
        answer: Self::Answer,
        held: impl FnOnce() -> BTreeSet<Hash>,
    ) -> Result<(Said<Self>, Policy), String>;

    /// Whether a reading with or without signatures reads this node.
    fn reads(&self, signatures: bool) -> bool;

    /// What a reading of `rows` reads, with the literal of each, or the nodes it waits for.
    fn reading<'r>(rows: Vec<&'r Self>, prints: &'r Prints, signatures: bool)
    -> Literals<'r, Self>;

    /// The nodes of `rows` a reading lacks, in two parts to fetch in turn.
    fn lacking<'r>(rows: Vec<&'r Self>, prints: &'r Prints) -> (Vec<Lack<'r>>, Vec<Lack<'r>>);
}

/// What a store's answer says of the pull beside its objects.
#[derive(serde::Deserialize)]
struct Behind {
    #[serde(default)]
    rest: u64,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    weight: u64,
}

fn names(heads: &[String]) -> Result<BTreeSet<Hash>, String> {
    heads
        .iter()
        .map(|h| Hash::new(h.clone()).map_err(|e| e.to_string()))
        .collect()
}

impl<E: Opened> Rows<E> for Object {
    type Answer = ObjectsPayload;

    fn piece(text: &str) -> Result<Piece<ObjectsPayload>, String> {
        let objects: ObjectsPayload = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let behind: Behind = serde_json::from_str(text).map_err(|e| e.to_string())?;
        Ok(Piece {
            epoch: objects.epoch,
            since: objects.since,
            rest: behind.rest,
            size: behind.size,
            weight: behind.weight,
            heads: names(&objects.heads)?,
            answer: objects,
        })
    }

    fn said(
        schema: &E::Vocabulary,
        answer: ObjectsPayload,
        _: impl FnOnce() -> BTreeSet<Hash>,
    ) -> Result<(Said<Object>, Policy), String> {
        let said = object_stores::said::<E>(schema, answer).map_err(|e| e.to_string())?;
        Ok((said, Policy::default()))
    }

    fn reads(&self, signatures: bool) -> bool {
        signatures || !self.is_signature()
    }

    fn reading<'r>(rows: Vec<&'r Object>, _: &'r Prints, signatures: bool) -> Literals<'r, Object> {
        Ok(rows
            .into_iter()
            .filter(|o| Rows::<E>::reads(*o, signatures))
            .map(|o| (o.name(), o.literal()))
            .collect())
    }

    fn lacking<'r>(_: Vec<&'r Object>, _: &'r Prints) -> (Vec<Lack<'r>>, Vec<Lack<'r>>) {
        (Vec::new(), Vec::new())
    }
}

impl Rows<Event> for Skeletal<ChainHeader> {
    type Answer = ChainSkeleton;

    fn piece(text: &str) -> Result<Piece<ChainSkeleton>, String> {
        let a: ChainSkeleton = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let heads = match &a.heads {
            // The heads the asker names: no move of the box's to compare a refusal against.
            Heads::Held => BTreeSet::new(),
            Heads::These { heads } => names(heads)?,
        };
        Ok(Piece {
            epoch: a.epoch,
            since: a.since,
            rest: a.rest as u64,
            size: a.size as u64,
            weight: a.weight as u64,
            heads,
            answer: a,
        })
    }

    fn said(
        _: &<Event as prodrome_data::schema::Schema>::Vocabulary,
        answer: ChainSkeleton,
        held: impl FnOnce() -> BTreeSet<Hash>,
    ) -> Result<(Said<Self>, Policy), String> {
        let policy = Policy {
            untrusted: answer.untrusted.iter().cloned().collect(),
            root: answer.root.clone(),
        };
        let said = replica::said(replica::Answer::from(answer), held).map_err(|e| e.to_string())?;
        Ok((said, policy))
    }

    /// A chain's fold reads every object, signatures included.
    fn reads(&self, _: bool) -> bool {
        true
    }

    fn reading<'r>(rows: Vec<&'r Self>, prints: &'r Prints, _: bool) -> Literals<'r, Self> {
        match chain_skeleton::standing(&rows, prints) {
            suzatary_skeleton::reading::Standing::Whole(literals) => Ok(literals),
            suzatary_skeleton::reading::Standing::Fetching(lacking) => Err(lacking),
        }
    }

    fn lacking<'r>(rows: Vec<&'r Self>, prints: &'r Prints) -> (Vec<Lack<'r>>, Vec<Lack<'r>>) {
        let named = |nodes: Vec<&'r Self>| {
            nodes
                .into_iter()
                .map(|node| Lack {
                    hash: node.name(),
                    size: node.size(),
                })
                .collect()
        };
        let (first, rest) = chain_skeleton::lacking_first(&rows, prints);
        (named(first), named(rest))
    }
}

/// The inbox's skeleton as the box serves it: the objects a fold reads are fetched by name, the
/// open proposals' first, and its own work runs around each landing (`inboxsync.ts`).
impl Rows<InboxEvent> for Skeletal<InboxHeader> {
    type Answer = InboxSkeleton;

    const SETTLES: Settles = Settles::Around;

    fn piece(text: &str) -> Result<Piece<InboxSkeleton>, String> {
        let a: InboxSkeleton = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let heads = match &a.heads {
            Heads::Held => BTreeSet::new(),
            Heads::These { heads } => names(heads)?,
        };
        Ok(Piece {
            epoch: a.epoch,
            since: a.since,
            rest: a.rest as u64,
            size: a.size as u64,
            weight: a.weight as u64,
            heads,
            answer: a,
        })
    }

    fn said(
        _: &<InboxEvent as prodrome_data::schema::Schema>::Vocabulary,
        answer: InboxSkeleton,
        held: impl FnOnce() -> BTreeSet<Hash>,
    ) -> Result<(Said<Self>, Policy), String> {
        let said = replica::said(replica::Answer::from(answer), held).map_err(|e| e.to_string())?;
        Ok((said, Policy::default()))
    }

    fn reads(&self, signatures: bool) -> bool {
        signatures || self.header().read_by_a_fold()
    }

    fn reading<'r>(rows: Vec<&'r Self>, prints: &'r Prints, _: bool) -> Literals<'r, Self> {
        match inbox_replica::standing(&rows, prints) {
            suzatary_skeleton::reading::Standing::Whole(literals) => Ok(literals),
            suzatary_skeleton::reading::Standing::Fetching(lacking) => Err(lacking),
        }
    }

    fn lacking<'r>(rows: Vec<&'r Self>, prints: &'r Prints) -> (Vec<Lack<'r>>, Vec<Lack<'r>>) {
        let named = |nodes: Vec<&'r Self>| {
            nodes
                .into_iter()
                .map(|node| Lack {
                    hash: node.name(),
                    size: node.size(),
                })
                .collect()
        };
        let (first, rest) = inbox_replica::lacking_first(&rows, prints);
        (named(first), named(rest))
    }
}
