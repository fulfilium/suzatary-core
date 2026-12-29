//! The Inbox as a part of the state that every device and the box share.
//!
//! A device writes one thing, the owner's [`Tap`] on a card. The box writes the rest: it asks,
//! answers and removes. [`Taps`] is what a page draws a tap over.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use prodrome_data::event::{Actor, Hash, canonical};
use prodrome_data::literal::Datetime;
use prosopon_store::objects::History;
use prosopon_store::proof::Signed;
use prosopon_store::shelf::{Folded, Recorded};
use suzatary_inbox::secretary::inbox::{Fold, Object, ProposalId};
use suzatary_inbox::secretary::inbox_event::{InboxEvent, Said};
use suzatary_inbox::secretary::tap_answer::TapAnswer;
use viewtree::state::{Part, Writers};

pub mod opening;

// An Inbox with cards in it, for the laws of the pages: test support.
#[cfg(feature = "nothing")]
#[path = "../tests/support/drawn.rs"]
pub mod drawn;

/// The owner's answer to one card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tap {
    pub proposal: ProposalId,
    pub answer: TapAnswer,
}

/// Whether a card asks for a tap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asks {
    /// It asks, and no tap on it waits for the box.
    Open,
    /// A tap on it waits for the box to answer.
    Tapped,
    /// It is settled: a tap changes nothing.
    Closed,
}

/// How a card stands in the writes that a device holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stand {
    /// The box's newest writes on the card. A drawing of the card names them as they were then.
    pub said: Vec<String>,
    /// The box's older writes on the card.
    pub under: Vec<String>,
    pub asks: Asks,
}

impl Stand {
    /// Whether the holder has everything that a drawing of the card was made from: `over` names the box's newest writes in it.
    #[must_use]
    pub fn holds(&self, over: &[String]) -> bool {
        over.iter()
            .all(|name| self.said.contains(name) || self.under.contains(name))
    }

    /// Whether a drawing made from `over` is of now.
    #[must_use]
    pub fn drew(&self, over: &[String]) -> bool {
        self.said.len() == over.len() && over.iter().all(|name| self.said.contains(name))
    }

    fn of(object: &Object) -> Self {
        let names = |hashes: &[Hash]| hashes.iter().map(ToString::to_string).collect();
        Self {
            said: names(&object.said),
            under: names(&object.under),
            asks: if !object.reading.performs() {
                Asks::Closed
            } else if object.taps.is_empty() {
                Asks::Open
            } else {
                Asks::Tapped
            },
        }
    }
}

/// The cards that the holder has the asking of, each as it stands.
pub struct Taps;

impl Part for Taps {
    /// By the text of the card's id.
    type Value = BTreeMap<String, Stand>;
    type Event = Tap;
    type Key = ProposalId;
    /// A tap closes nothing and names nothing in the value, so two of them read alike in either order.
    const WRITERS: Writers = Writers::Commute;

    fn apply(cards: &mut Self::Value, tap: &Tap) {
        if let Some(card) = cards.get_mut(tap.proposal.as_str()) {
            card.asks = match card.asks {
                Asks::Open | Asks::Tapped => Asks::Tapped,
                Asks::Closed => Asks::Closed,
            };
        }
    }

    fn key(tap: &Tap) -> ProposalId {
        tap.proposal.clone()
    }
}

impl Recorded for Taps {
    type Kind = InboxEvent;

    fn print(tap: &Tap, at: Datetime, actor: &str) -> Result<String, String> {
        Ok(canonical(&InboxEvent {
            proposal: tap.proposal.clone(),
            at,
            actor: Actor::new(actor).map_err(|e| e.to_string())?,
            said: Said::Tapped(tap.answer.clone()),
        }))
    }

    /// The box's own writes are no event of the part, so a value that one of them moves is read again.
    fn event(event: &InboxEvent) -> Option<Tap> {
        match &event.said {
            Said::Tapped(answer) => Some(Tap {
                proposal: event.proposal.clone(),
                answer: answer.clone(),
            }),
            Said::Asked(_) | Said::Responded(_) | Said::Removed => None,
        }
    }
}

impl Folded<Taps, Signed> for Taps {
    fn read(history: &History<'_, InboxEvent, Signed>) -> Result<Self::Value, String> {
        let fold = Fold::of(&history.dag().nodes().map_err(|e| e.to_string())?);
        let stands = fold
            .objects()
            .map(|object| (object.id.as_str().to_owned(), Stand::of(object)));
        Ok(stands.collect())
    }
}
