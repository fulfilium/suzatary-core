//! How a program on a device opens the Inbox. The worker that keeps it and each page that draws it open it alike.

use std::collections::BTreeSet;

use prodrome_data::event::{Actor, Envelope, parse_envelope};
use prodrome_data::genesis::Genesis;
use prodrome_data::sign::PublicKey;
use prodrome_json::FromJson;
use prosopon::kept::{Device, Line, Thing};
use prosopon_store::keeper::Threaded;
use prosopon_store::proof::{Keys, Signed, Writer};
use prosopon_store::run::Run;
use prosopon_store::server::{Says, Server, Stored};
use prosopon_store::shelf::Shelf;
use prosopon_store::tells::Readings;
use suzatary_inbox::secretary::inbox_event::{InboxEvent, InboxVocabulary};
use viewtree::replica::Store;
use viewtree::state::Holder;

use crate::Taps;

/// The Inbox as a device holds it.
pub type Held = Shelf<Taps, Signed, Server>;

/// What a store of the Inbox on a device does with it.
#[derive(Debug, Clone, PartialEq, Eq, FromJson)]
#[serde(tag = "type")]
enum Who {
    /// Somebody the box names, on a device that signs with `key`. The thread is this too: a store shows as its own only
    /// what its writer wrote.
    Writes { actor: String, key: String },
    /// A device that holds no key, or somebody whom the box does not let write.
    Reads,
}

#[derive(Debug, FromJson)]
struct Seed {
    /// The name of this opening of the program.
    run: Run,
    who: Who,
    /// The box's own key, which says whose the other keys are.
    root: String,
    store: Begins,
    device: Device,
}

/// What a device opens the Inbox with.
#[derive(Debug, FromJson)]
#[serde(untagged)]
enum Begins {
    /// What the box answered a device that did not have the Inbox.
    Told(Box<Stored>),
    /// [`kept`].
    Kept(String),
}

impl Seed {
    /// The Inbox as the server's answer `store` begins it, with what the device kept.
    fn told(&self, store: &Stored) -> Result<Held, String> {
        Shelf::open(&InboxVocabulary, self.writer()?, store, &self.device)
    }

    /// The Inbox of `genesis`, of which the box has said nothing yet, with what `device` kept.
    fn unheard(&self, genesis: &Genesis, device: &Device) -> Result<Held, String> {
        Shelf::kept(&InboxVocabulary, self.writer()?, genesis, device)
    }

    fn writer(&self) -> Result<Writer<Keys>, String> {
        let root = PublicKey::new(&self.root).map_err(|e| e.to_string())?;
        // A store has a writer even where nothing is written.
        let (actor, key) = match &self.who {
            Who::Writes { actor, key } => (
                actor.as_str(),
                PublicKey::new(key).map_err(|e| e.to_string())?,
            ),
            Who::Reads => ("reader", root.clone()),
        };
        Ok(Writer {
            run: self.run,
            actor: Actor::new(actor).map_err(|e| e.to_string())?,
            // The device is its own root, so that its answers stand on its screen before the box knows its key.
            key: Keys {
                root: key.clone(),
                key,
                roots: BTreeSet::from([root]),
            },
            // A page says when a tap was made by the wall clock.
            epoch: 0,
        })
    }
}

/// Which Inbox a program opens, and who writes in it there. Two openings with one of these begin the same talk: what the
/// second one brings, the talk that stands has heard, or hears from the device and the box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opens {
    who: Who,
    root: String,
    genesis: Genesis,
}

/// The most things that a page reads in one step. Each signature among them is checked then, and with some hundreds of
/// cards the whole takes a browser a third of a second.
const SLICE: usize = 64;

/// The Inbox while a page reads what its device kept and the box told, a slice at a time. It draws no card's tap from a
/// part: the objects that say a card is answered can be in the slices to come.
///
/// To the page the device keeps what the box told too: the worker told the page of it, and is the one that keeps it.
#[derive(Clone, FromJson)]
#[serde(try_from = "Seed")]
pub struct Begun {
    opens: Opens,
    held: Held,
    /// The signatures are last, and so read first: a write of this person without its signature is one that this device is
    /// to sign, and another device of theirs can have signed it.
    left: Vec<Thing>,
}

pub enum Read {
    Part(Begun),
    Whole(Opens, Held),
}

impl Begun {
    #[must_use]
    pub const fn opens(&self) -> &Opens {
        &self.opens
    }

    /// Reads one slice more. The short one comes first: a small Inbox is whole at once, and in a large one no full slice
    /// is read in the step in which the page opens on the whole.
    ///
    /// # Errors
    /// The store with these objects has no honest reading.
    pub fn more(mut self) -> Result<Read, String> {
        let things = match self.left.len() % SLICE {
            0 if self.left.is_empty() => return Ok(Read::Whole(self.opens, self.held)),
            0 => self.left.split_off(self.left.len() - SLICE),
            short => self.left.split_off(self.left.len() - short),
        };
        let small = self.left.is_empty() && things.len() < SLICE;
        let line = Says::Device(Line::Heard { things });
        self.held.join(&Holder::Device, &line)?;
        Ok(if small {
            Read::Whole(self.opens, self.held)
        } else {
            Read::Part(self)
        })
    }
}

impl TryFrom<Seed> for Begun {
    type Error = String;

    fn try_from(seed: Seed) -> Result<Self, String> {
        let told = match &seed.store {
            Begins::Told(store) => store.letter.0.prints.as_slice(),
            Begins::Kept(print) => std::slice::from_ref(print),
        };
        let genesis = begins(told.iter().map(String::as_str))
            .ok_or("what the box told does not begin the Inbox")?;
        let told = told.iter().cloned().map(Thing::from);
        let things = seed.device.things().iter().cloned().chain(told);
        let (signatures, others): (Vec<_>, Vec<_>) =
            things.partition(|thing| thing.bytes().starts_with(b"Signed("));
        Ok(Self {
            held: seed.unheard(&genesis, &Device::Barred)?,
            left: [others, signatures].concat(),
            opens: Opens {
                who: seed.who,
                root: seed.root,
                genesis,
            },
        })
    }
}

/// The Inbox with all that its device kept, for the program that keeps it.
#[derive(FromJson)]
#[serde(try_from = "Seed")]
pub struct Opening(Held);

impl TryFrom<Seed> for Opening {
    type Error = String;

    fn try_from(seed: Seed) -> Result<Self, String> {
        match &seed.store {
            Begins::Told(store) => seed.told(store),
            Begins::Kept(print) => {
                let genesis =
                    genesis(print).ok_or("what the device kept does not begin the Inbox")?;
                seed.unheard(&genesis, &seed.device)
            }
        }
        .map(Self)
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
        Readings::default()
    }
}

/// The genesis of the Inbox that `device` keeps, as it is printed: a device opens with it where it does not ask the box.
/// Nothing while the device has not heard which Inbox the box holds.
#[must_use]
pub fn kept(device: &Device) -> Option<&str> {
    let mut things = device.things().iter().filter_map(|thing| thing.text().ok());
    things.find(|print| genesis(print).is_some())
}

/// The first genesis among `prints`.
fn begins<'a>(mut prints: impl Iterator<Item = &'a str>) -> Option<Genesis> {
    prints.find_map(genesis)
}

fn genesis(print: &str) -> Option<Genesis> {
    match parse_envelope::<InboxEvent>(&InboxVocabulary, print) {
        Ok(Envelope::Genesis(genesis)) => Some(genesis),
        _ => None,
    }
}
