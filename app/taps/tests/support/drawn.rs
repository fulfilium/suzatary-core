//! An Inbox of the box with a few cards in it, and what a page opens with: test support.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::change::mk_change;
use prodrome_data::event::{Actor, Envelope, Hash, canonical_envelope, parse_envelope, seal_hash};
use prodrome_data::genesis::{Genesis, mk_genesis};
use prodrome_data::literal::Datetime;
use prodrome_data::sign::PublicKey;
use prosopon::kept::{Device, Name, Thing};
use prosopon_store::office::{Office, Record};
use prosopon_store::proof::{Keys, Signed, Writer, added, signed_by};
use prosopon_store::run::Run;
use prosopon_store::server::Stored;
use suzatary_connect::cast::keys;
use suzatary_inbox::drawn::asked;
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::inbox_event::{InboxEvent, InboxVocabulary, Said};
use suzatary_inbox::secretary::responded::{Responded, Tried};
use viewtree::replica::Needs;

use crate::Taps;

/// A second of the morning on which the cards were asked.
#[must_use]
pub fn at(second: u32) -> Datetime {
    Datetime::new(2026, 12, 1, 9, 0, second, 0).expect("an instant")
}

fn actor(name: &str) -> Actor {
    Actor::new(name).expect("an actor")
}

fn genesis() -> Genesis {
    mk_genesis("inbox", &"0".repeat(32)).expect("a genesis")
}

/// `by` says `said` of `card`, after `deps`.
#[must_use]
pub fn change(
    deps: Vec<Hash>,
    by: &str,
    card: &ProposalId,
    second: u32,
    said: Said,
) -> Envelope<InboxEvent> {
    let begun = seal_hash(&Envelope::<InboxEvent>::Genesis(genesis()));
    let event = InboxEvent {
        proposal: card.clone(),
        at: at(second),
        actor: actor(by),
        said,
    };
    Envelope::Change(mk_change(begun, deps, event).expect("a change"))
}

/// What makes `written` the box's own to tell: the root key known for each who wrote, and its signature on each.
fn vouched(
    begun: &Genesis,
    written: Vec<Envelope<InboxEvent>>,
    more: &[(Actor, PublicKey)],
) -> Record {
    let who: BTreeSet<Actor> = written
        .iter()
        .filter_map(|object| match object {
            Envelope::Change(change) => Some(change.event.actor.clone()),
            Envelope::Genesis(_)
            | Envelope::Sealed { .. }
            | Envelope::Woven { .. }
            | Envelope::Snapshot { .. }
            | Envelope::KeyAdded { .. }
            | Envelope::KeyRevoked { .. }
            | Envelope::Signed { .. } => None,
        })
        .collect();
    let known: Vec<(Actor, PublicKey)> = who
        .into_iter()
        .map(|who| (who, keys::root()))
        .chain(more.iter().cloned())
        .collect();
    Record {
        prints: signed_by(
            &keys::secret(keys::ROOT),
            [added(begun, &known), written].concat(),
        )
        .iter()
        .map(canonical_envelope)
        .collect(),
        refused: BTreeMap::new(),
    }
}

/// The box as it writes for the shared state.
fn boxes<K>(key: K) -> Writer<K> {
    Writer {
        run: Run::from([7; 32]),
        actor: actor("assistant"),
        key,
        epoch: 0,
    }
}

/// The box's Inbox with `written` in it, each signed by the root key, and the phone's key known.
#[must_use]
pub fn office(written: Vec<Envelope<InboxEvent>>) -> Office<Taps, Signed> {
    let key = Keys {
        key: keys::secret(keys::ROOT),
        root: keys::root(),
        roots: [keys::root()].into(),
    };
    let phone = (actor("device0"), keys::secret(keys::PHONE).public());
    let mut office =
        Office::open(&InboxVocabulary, boxes(key), "inbox", []).expect("the store opens");
    office
        .restore(&vouched(&genesis(), written, &[phone]))
        .expect("the store goes on");
    office
}

/// What the box tells a page that has nothing yet of an Inbox that began at `begun` and holds `written`.
#[must_use]
pub fn told(begun: &Genesis, written: Vec<Envelope<InboxEvent>>) -> Stored {
    let key = Keys {
        key: keys::secret(keys::ROOT),
        root: keys::root(),
        roots: BTreeSet::new(),
    };
    Office::<Taps, Signed>::over(
        &InboxVocabulary,
        boxes(key),
        begun,
        &vouched(begun, written, &[]),
    )
    .expect("the store goes on")
    .frame(&Needs::everything())
    .expect("the box tells its Inbox")
}

fn asking(card: &str) -> Envelope<InboxEvent> {
    let card = ProposalId::new(card).expect("a card's id");
    let said = Said::Asked(Box::new(asked()));
    change(Vec::new(), "assistant", &card, 0, said)
}

/// What a row of `card` was drawn from, where the box only asked it.
#[must_use]
pub fn over(card: &str) -> Vec<String> {
    vec![seal_hash(&asking(card)).to_hex()]
}

/// The box's Inbox while taps come to it.
#[derive(Clone)]
pub struct Asked {
    written: Vec<Envelope<InboxEvent>>,
    refused: BTreeMap<String, String>,
}

impl Asked {
    /// The box asked these cards.
    #[must_use]
    pub fn of(cards: &[&str]) -> Self {
        Self {
            written: cards.iter().copied().map(asking).collect(),
            refused: BTreeMap::new(),
        }
    }

    fn on<'a>(&'a self, card: &'a ProposalId) -> impl Iterator<Item = Hash> + 'a {
        let on = move |object: &&Envelope<InboxEvent>| match object {
            Envelope::Change(change) => change.event.proposal == *card,
            Envelope::Genesis(_)
            | Envelope::Sealed { .. }
            | Envelope::Woven { .. }
            | Envelope::Snapshot { .. }
            | Envelope::KeyAdded { .. }
            | Envelope::KeyRevoked { .. }
            | Envelope::Signed { .. } => false,
        };
        self.written.iter().filter(on).map(seal_hash)
    }

    /// The box has the tap printed as `tap`.
    pub fn takes(&mut self, tap: &str) {
        let tap = parse_envelope(&InboxVocabulary, tap).expect("a tap's print");
        self.written.push(tap);
    }

    /// The box does not take the tap of this name.
    pub fn refuses(&mut self, tap: String, words: &str) {
        self.refused.insert(tap, words.to_owned());
    }

    /// The box's Inbox has or refused the tap of this name.
    #[must_use]
    pub fn has(&self, tap: &Name) -> bool {
        self.refused.contains_key(&tap.to_hex())
            || self
                .written
                .iter()
                .any(|object| seal_hash(object).to_hex() == tap.to_hex())
    }

    /// The box, which began again from an older copy, has back what it once told in `heard`.
    pub fn returned(&mut self, heard: &Self) {
        for object in &heard.written {
            if !self.written.contains(object) {
                self.written.push(object.clone());
            }
        }
        self.refused.extend(heard.refused.clone());
    }

    /// The box answers what it has on `card`.
    pub fn answers(&mut self, card: &str, answer: Responded) {
        let card = ProposalId::new(card).expect("a card's id");
        let deps = self.on(&card).collect();
        let second = self.written.len().try_into().expect("a second");
        let answer = Said::Responded(answer);
        self.written
            .push(change(deps, "assistant", &card, second, answer));
    }

    /// What the box tells a page that has nothing yet.
    #[must_use]
    pub fn told(&self) -> serde_json::Value {
        let office = office(self.written.clone());
        let mut told = office
            .frame(&Needs::everything())
            .expect("the box tells its Inbox");
        told.refused.clone_from(&self.refused);
        serde_json::to_value(told).expect("a print")
    }

    /// What a row of `card` is drawn from.
    #[must_use]
    pub fn over(&self, card: &str) -> Vec<String> {
        let mut stands = office(self.written.clone()).read::<Taps>().expect("reads");
        stands.remove(card).expect("the box asked the card").said
    }
}

/// What the box says of a tap that it tried, where nothing was sent.
#[must_use]
pub fn not_sent() -> Responded {
    Responded::Tried {
        attempt: 1,
        tried: Tried::NotSent {
            reason: "The post failed.".to_owned(),
        },
    }
}

/// What the page of a person who writes opens with, on a device that keeps nothing yet, where the box holds `cards`.
#[must_use]
pub fn opening(cards: &[&str]) -> serde_json::Value {
    opened(&Asked::of(cards).told(), Vec::new())
}

/// What the page of a person who writes opens with, where the box told `store` and the device keeps `things`.
#[must_use]
pub fn opened(store: &serde_json::Value, things: Vec<Thing>) -> serde_json::Value {
    serde_json::json!({
        "run": "1".repeat(64),
        "who": {
            "type": "Writes",
            "actor": "device0",
            "key": keys::secret(keys::PHONE).public().as_str(),
        },
        "root": keys::root().as_str(),
        "store": store,
        "device": Device::Lasting { things },
    })
}
