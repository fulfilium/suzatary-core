//! The inbox's schema: a proposal asked, and each response to it.
//!
//! An asking writes the content register; a response writes the state register, whose
//! [`Phase`](crate::secretary::phase::Phase)s are inflationary, so the store refuses a response
//! below or beside the reading it supersedes. Its valuation is a [`Price`] alone.

use prodrome_data::event::Actor;
use prodrome_data::fold::Product as _;
use prodrome_data::instant::FplError;
use prodrome_data::literal::codec::{
    Constructor, Fields, Literal, Sum as _, headed, headed_constructors,
};
use prodrome_data::literal::{Datetime, ProdromeError, Table, Value, Vocabulary};
use prodrome_data::schema::Schema;
use prodrome_reading::schema::Price;
use prodrome_term::term::Term;

use crate::secretary::inbox::{Asked, ProposalId};
use crate::secretary::inbox_registers::{InboxRegister, InboxRegisters};
use crate::secretary::responded::Responded;
use crate::secretary::tap_answer::TapAnswer;

#[derive(Debug, Clone, PartialEq)]
pub struct InboxEvent {
    pub proposal: ProposalId,
    /// When its writer recorded it: data, never an order.
    pub at: Datetime,
    pub actor: Actor,
    pub said: Said,
}

#[derive(Debug, Clone, PartialEq, Literal)]
#[literal(crate = prodrome_data)]
pub enum Said {
    Asked(Box<Asked>),
    Responded(Responded),
    /// The owner's tap, which a tab writes; every other kind is the box's.
    Tapped(TapAnswer),
    /// The card is gone from the store: settled, and of a kind no build reads, so a migration of
    /// the stored forms wrote this in place of its asking and left out its answers. A line that
    /// names it reads as removed, never as a card lost.
    Removed,
}

/// The constructors and their declared fields, in print order, each after the event's head.
pub const SIGNATURES: &[Constructor] = headed_constructors!(
    head: ["proposal", "at", "actor"],
    sums: [Said::CONSTRUCTORS],
);

/// The inbox's whitelist: its constructors, an act's, then §7's terms for a spec.
#[derive(Debug, Clone, Default)]
pub struct InboxVocabulary;

impl Vocabulary for InboxVocabulary {
    fn signature(&self, name: &str) -> Option<prodrome_data::literal::Signature<'_>> {
        Table(SIGNATURES)
            .find(name)
            .or_else(|| Table(crate::secretary::act_vocabulary::SIGNATURES.as_slice()).find(name))
            .or_else(|| prodrome_term::term::schema::signatures().signature(name))
    }
}

// By hand: an event schema with a head of its own, which the derive does not write.
impl Schema for InboxEvent {
    type Vocabulary = InboxVocabulary;
    type Key = ProposalId;
    type Register = InboxRegister;

    fn registers(_: &InboxVocabulary) -> Vec<InboxRegister> {
        vec![
            InboxRegister::Content,
            InboxRegister::State,
            InboxRegister::Tap,
        ]
    }

    type Registers<'a> = InboxRegisters<'a>;

    fn to_value(&self) -> Value {
        let (body, values) = self.said.arm();
        headed(
            vec![
                ("proposal", self.proposal.to_value()),
                ("at", self.at.to_value()),
                ("actor", self.actor.to_value()),
            ],
            body,
            values,
        )
    }

    fn from_value(_: &InboxVocabulary, value: Value) -> Result<Self, ProdromeError> {
        let mut fields = Fields::among(value.clone(), "InboxEvent", SIGNATURES)?;
        Ok(InboxEvent {
            proposal: fields.get("proposal")?,
            at: fields.get("at")?,
            actor: fields.get("actor")?,
            said: Said::from_value(value)?,
        })
    }

    fn key(&self) -> &ProposalId {
        &self.proposal
    }

    fn at(&self) -> Datetime {
        self.at
    }

    fn actor(&self) -> &Actor {
        &self.actor
    }

    fn writes(&self) -> impl Iterator<Item = InboxRegister> {
        std::iter::once(match self.said {
            Said::Asked(_) | Said::Removed => InboxRegister::Content,
            Said::Responded(_) => InboxRegister::State,
            Said::Tapped(_) => InboxRegister::Tap,
        })
    }
}

/// One term per content candidate, so askings that disagree price as the more urgent (`Least`).
impl Price for InboxEvent {
    fn terms(registers: &InboxRegisters<'_>) -> Result<Vec<Term>, FplError> {
        Ok(registers
            .reading(InboxRegister::Content)
            .into_iter()
            .filter_map(|stamp| match &stamp.event.said {
                Said::Asked(asked) => Some(asked.price.term()),
                Said::Responded(_) | Said::Tapped(_) | Said::Removed => None,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secretary::responded::Tried;

    #[test]
    fn no_constructor_is_a_term_or_an_envelope() {
        suzatary_base::own::assert_own(SIGNATURES);
    }

    /// An attempt prints as itself and reads back at the widest it holds, and none is below one.
    #[test]
    fn an_attempt_round_trips_at_its_widest() {
        use prodrome_data::event::{canonical, parse_event};
        let event = |attempt| InboxEvent {
            proposal: ProposalId::new("p0").expect("an id"),
            at: Datetime::new(2026, 10, 12, 9, 0, 0, 0).expect("an instant"),
            actor: Actor::new("ada").expect("an actor"),
            said: Said::Responded(Responded::Tried {
                attempt,
                tried: Tried::NotSent {
                    reason: "refused".to_owned(),
                },
            }),
        };
        let widest = event(u32::MAX);
        assert_eq!(
            parse_event(&InboxVocabulary, &canonical(&widest)),
            Ok(widest)
        );
        assert!(parse_event::<InboxEvent>(&InboxVocabulary, &canonical(&event(0))).is_err());
    }
}
