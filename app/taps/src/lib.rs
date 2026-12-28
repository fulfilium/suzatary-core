//! The Inbox as a part of the state that every device and the box share.
//!
//! A device writes one thing, the owner's [`Tap`] on a card. The box writes the rest: it asks,
//! answers and removes. [`Taps`] is what a page draws a tap over, and [`Door`] is what the box
//! says of one.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use prodrome_data::event::{Actor, canonical};
use prodrome_data::literal::Datetime;
use prodrome_data::sign::PublicKey;
use prodrome_json::FromJson;
use prosopon_store::objects::History;
use prosopon_store::office::{Case, Judges, Verdict};
use prosopon_store::proof::Signed;
use prosopon_store::shelf::{Folded, Recorded};
use serde::Serialize;
use suzatary_inbox::secretary::inbox::{Fold, Object, ProposalId};
use suzatary_inbox::secretary::inbox_event::{InboxEvent, Said};
use suzatary_inbox::secretary::inbox_rule;
use suzatary_inbox::secretary::sending::Sending;
use suzatary_inbox::secretary::tap_answer::TapAnswer;
use suzatary_signatures::signatures::Seat;
use viewtree::state::{Part, Writers};

/// The owner's answer to one card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tap {
    pub proposal: ProposalId,
    pub answer: TapAnswer,
}

/// Whether a card asks for a tap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, FromJson)]
pub enum Asks {
    /// It asks, and no tap on it waits for the box.
    Open,
    /// A tap on it waits for the box to answer.
    Tapped,
    /// It is settled: a tap changes nothing.
    Closed,
}

/// How a card stands in the writes that a device holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson)]
pub struct Stand {
    /// The box's newest writes on the card. A drawing of the card is of now when it names the same.
    pub said: Vec<String>,
    pub asks: Asks,
}

impl Stand {
    fn of(object: &Object) -> Self {
        Self {
            said: object.said.iter().map(ToString::to_string).collect(),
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

/// What each card that the box holds does when it is performed.
struct Cards;

impl Part for Cards {
    type Value = BTreeMap<ProposalId, Sending>;
    type Event = Tap;
    type Key = ProposalId;
    const WRITERS: Writers = Writers::Commute;
    /// A tap changes nothing of what a card does.
    fn apply(_: &mut Self::Value, _: &Tap) {}
    fn key(tap: &Tap) -> ProposalId {
        tap.proposal.clone()
    }
}

impl Folded<Taps, Signed> for Cards {
    fn read(history: &History<'_, InboxEvent, Signed>) -> Result<Self::Value, String> {
        Ok(inbox_rule::cards(history.dag()))
    }
}

/// The box's door to the Inbox, which knows the deployment's root key.
#[derive(Debug, Clone)]
pub struct Door {
    pub root: PublicKey,
}

impl Judges<Taps, Signed> for Door {
    fn judge(&mut self, case: &Case<'_, Taps, Signed>) -> Result<Verdict, String> {
        let by = if *case.by == self.root {
            Seat::Operator
        } else {
            Seat::Device
        };
        let judged = inbox_rule::judge(case.event, by, &case.now::<Cards>()?);
        Ok(match judged {
            Ok(()) => Verdict::Takes,
            Err(words) => Verdict::Refuses {
                words: words.to_owned(),
            },
        })
    }
}
