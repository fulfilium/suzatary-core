//! How a program on a device opens the Inbox. The worker that keeps it and each page that draws it open it alike.

use std::collections::BTreeSet;

use prodrome_data::event::{Actor, Envelope, parse_envelope};
use prodrome_data::sign::PublicKey;
use prodrome_json::FromJson;
use prosopon::kept::Device;
use prosopon_store::keeper::Threaded;
use prosopon_store::proof::{Keys, Signed, Writer};
use prosopon_store::run::Run;
use prosopon_store::server::{Server, Stored, opening};
use prosopon_store::shelf::Shelf;
use prosopon_store::tells::Readings;
use suzatary_inbox::secretary::inbox_event::{InboxEvent, InboxVocabulary};

use crate::Taps;

/// The name of the reading that answers how each card stands.
pub const TAPS: &str = "taps";

/// The Inbox as a device holds it.
pub type Held = Shelf<Taps, Signed, Server>;

/// What a store of the Inbox on a device does with it.
#[derive(Debug, FromJson)]
#[serde(tag = "type")]
enum Who {
    /// A page of somebody the box names, on a device that signs with `key`.
    Writes { actor: String, key: String },
    /// The thread of a device that signs with `key`: it holds what the pages write and writes nothing itself.
    Keeps { key: String },
    /// Any store of a device that holds no key, and a page of somebody whom the box does not let write.
    Reads,
}

#[derive(Debug, FromJson)]
struct Seed {
    /// The name of this opening of the program.
    run: Run,
    who: Who,
    /// The box's own key, which says whose the other keys are.
    root: String,
    /// The wall clock, in ms since 1970, when the program's clock read zero.
    epoch: u64,
    /// What the box told, or [`kept`].
    store: Stored,
    device: Device,
}

#[derive(FromJson)]
#[serde(try_from = "Seed")]
pub struct Opening(Held);

impl TryFrom<Seed> for Opening {
    type Error = String;

    fn try_from(seed: Seed) -> Result<Self, String> {
        let root = PublicKey::new(&seed.root).map_err(|e| e.to_string())?;
        // A store has a writer even where nothing is written.
        let (actor, key) = match seed.who {
            Who::Writes { actor, key } => (actor, PublicKey::new(&key).map_err(|e| e.to_string())?),
            Who::Keeps { key } => (
                "thread".to_owned(),
                PublicKey::new(&key).map_err(|e| e.to_string())?,
            ),
            Who::Reads => ("reader".to_owned(), root.clone()),
        };
        let writer = Writer {
            run: seed.run,
            actor: Actor::new(&actor).map_err(|e| e.to_string())?,
            // The device is its own root, so that its answers stand on its screen before the box knows its key.
            key: Keys {
                root: key.clone(),
                key,
                roots: BTreeSet::from([root]),
            },
            epoch: seed.epoch,
        };
        Shelf::open(&InboxVocabulary, writer, &seed.store, &seed.device).map(Self)
    }
}

impl From<Opening> for Held {
    fn from(Opening(held): Opening) -> Self {
        held
    }
}

impl Threaded for Taps {
    type Recorded = Self;
    type Proves = Signed;
    type Flags = Opening;

    fn readings() -> Readings<Self, Signed> {
        Readings::default().reading::<Self>(TAPS)
    }
}

/// The Inbox that `device` keeps, as the box would begin to tell it: a device opens with it where it has no network.
/// Nothing while the device has not heard which Inbox the box holds.
#[must_use]
pub fn kept(device: &Device) -> Option<Stored> {
    device.things().iter().find_map(|thing| {
        let Ok(Envelope::Genesis(genesis)) =
            parse_envelope::<InboxEvent>(&InboxVocabulary, thing.text().ok()?)
        else {
            return None;
        };
        Some(opening::<Taps>(&genesis))
    })
}
