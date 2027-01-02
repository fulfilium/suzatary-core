//! Whose turn a card is, and what the box does with one when the turn is its own.
//!
//! A yes is for one change. It carries to a card only as a [`Carried`], which is built from a change
//! of todos and from nothing else: a mail, a payment or a sign-in has no value of that type, so
//! no yes to one is ever used twice.

use prodrome_data::event::Actor;
use prodrome_data::literal::Datetime;

use crate::secretary::changes::Changeset;
use crate::secretary::inbox::{Object, ProposalId};
use crate::secretary::inbox_reading::{Answer, Reading};
use crate::secretary::proposal::Proposal;
use crate::secretary::responded::{Done, Performed, Responded, Tried, Withdrawal};
use crate::secretary::sameness::{same, untouched};

/// A tap that asked the box to perform a card, once the box has answered it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Yes {
    pub by: Actor,
    /// When it was given: the earlier of the phone's clock and the box's first answer to it, so
    /// a fast clock makes no yes younger than it is.
    pub at: Datetime,
}

/// Where a card comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    New,
    /// The refused card `of` written again, and the same change: its yes is this card's.
    Same {
        of: ProposalId,
        yes: Yes,
    },
    /// The refused card `of` written again as something else, which asks.
    Other {
        of: ProposalId,
    },
}

impl Origin {
    /// What `again`, the card that `refused` was written again as, comes from. A card that was itself
    /// written again holds no tap of its own, so a yes carries once and never further.
    #[must_use]
    pub(crate) fn of(refused: &Object, again: &Object) -> Self {
        let of = refused.id.clone();
        match (&refused.yes, &refused.asked.proposal, &again.asked.proposal) {
            (Some(yes), Proposal::Changes(one), Proposal::Changes(other)) if same(one, other) => {
                Self::Same {
                    of,
                    yes: yes.clone(),
                }
            }
            _ => Self::Other { of },
        }
    }
}

/// Who acts next on a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Person,
    Secretary,
    Box,
    /// It is settled, or nothing can act on it.
    Nobody,
}

/// What the box does of itself with a card whose turn is its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Work<'a> {
    /// Make the change while its yes [`Carried::holds`], and ask again where it does not.
    Perform(Carried<'a>),
    /// Its person is asked again, and why.
    Ask(Asking),
}

/// Why a card that had a yes asks for another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asking {
    /// A todo it names was written after the yes.
    Old,
    /// A mistake of ours stopped it, another version runs now, and it is nothing the box may
    /// repeat.
    Repaired,
}

impl Asking {
    /// What the card says above its button.
    const fn said(self) -> &'static str {
        match self {
            Self::Old => "one of these todos was changed after you said yes, so it asks you again",
            Self::Repaired => "the app was updated since, so it can be tried again",
        }
    }
}

impl From<Asking> for Performed {
    fn from(asking: Asking) -> Self {
        Performed::Tried(Tried::NotSent {
            reason: asking.said().to_owned(),
        })
    }
}

/// A change of todos with the yes it was given, on this card or on the one it was written from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carried<'a> {
    changes: &'a Changeset,
    yes: &'a Yes,
}

impl<'a> Carried<'a> {
    fn of(object: &'a Object) -> Option<Self> {
        let yes = match (&object.yes, &object.origin) {
            (Some(yes), _) | (None, Origin::Same { yes, .. }) => yes,
            (None, Origin::New | Origin::Other { .. }) => return None,
        };
        match &object.asked.proposal {
            Proposal::Changes(changes) => Some(Self { changes, yes }),
            Proposal::Email(_)
            | Proposal::Forward(_)
            | Proposal::Act(_)
            | Proposal::Remember(_)
            | Proposal::Decide(_) => None,
        }
    }

    #[must_use]
    pub fn changes(&self) -> &'a Changeset {
        self.changes
    }

    #[must_use]
    pub fn yes(&self) -> &'a Yes {
        self.yes
    }

    /// Whether `writes`, the chain's, leave its todos as they stood at the yes.
    #[must_use]
    pub fn holds<'w>(&self, writes: impl IntoIterator<Item = (&'w str, Datetime)>) -> bool {
        untouched(self.changes, self.yes.at, writes)
    }
}

impl Object {
    /// Who acts next on it.
    #[must_use]
    pub fn turn(&self) -> Turn {
        if !self.taps.is_empty() {
            return Turn::Box;
        }
        match &self.reading {
            Reading::Standing => match self.origin {
                Origin::Same { .. } => Turn::Box,
                Origin::New | Origin::Other { .. } => Turn::Person,
            },
            Reading::One(Answer { response, .. }) => match response {
                Responded::Tried { tried, .. } => match tried {
                    Tried::NotSent { .. }
                    | Tried::Lacks { .. }
                    | Tried::Unfinished { .. }
                    | Tried::Told { .. } => Turn::Person,
                    Tried::Refused { .. } => Turn::Secretary,
                    Tried::Running { .. } | Tried::Fault { .. } => Turn::Box,
                },
                Responded::Done(Done::MayHaveGone { .. }) => Turn::Person,
                Responded::Done(
                    Done::Sent { .. }
                    | Done::Found { .. }
                    | Done::Applied { .. }
                    | Done::Acted { .. },
                )
                | Responded::Looked(_)
                | Responded::Checked(_)
                | Responded::Dismissed { .. }
                | Responded::Withdrawn(_) => Turn::Nobody,
            },
            Reading::Conflict(_) => Turn::Person,
            Reading::Unreadable(_) => Turn::Nobody,
        }
    }

    /// What it owes the box that runs as `version`. A fault is looked at once in each version, so
    /// nothing repeats while the same program runs.
    #[must_use]
    pub fn owed(&self, version: &str) -> Option<Work<'_>> {
        if !self.taps.is_empty() {
            return None;
        }
        match &self.reading {
            Reading::Standing => match self.origin {
                Origin::Same { .. } => Carried::of(self).map(Work::Perform),
                Origin::New | Origin::Other { .. } => None,
            },
            Reading::One(Answer {
                response:
                    Responded::Tried {
                        tried: Tried::Fault { version: then, .. },
                        ..
                    },
                ..
            }) if then != version => {
                Some(Carried::of(self).map_or(Work::Ask(Asking::Repaired), Work::Perform))
            }
            Reading::One(_) | Reading::Conflict(_) | Reading::Unreadable(_) => None,
        }
    }

    /// Why the box refused it, while that is the secretary's to answer.
    #[must_use]
    pub fn refused(&self) -> Option<&str> {
        let Some(Responded::Tried {
            tried: Tried::Refused { reason },
            ..
        }) = self.reading.shown().map(|answer| &answer.response)
        else {
            return None;
        };
        (self.turn() == Turn::Secretary).then_some(reason)
    }

    /// Whether the secretary may write it again: a card the box refused that is not itself one
    /// written again. Any other refusal is for its person to hear of.
    #[must_use]
    pub fn rewritable(&self) -> bool {
        self.turn() == Turn::Secretary && self.origin == Origin::New
    }

    /// How the later card `by` takes its place: written again where the box had refused it.
    #[must_use]
    pub fn superseded(&self, by: ProposalId) -> Withdrawal {
        if self.turn() == Turn::Secretary {
            Withdrawal::WrittenAgain { by }
        } else {
            Withdrawal::Superseded
        }
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use suzatary_base::escape::escape_markup;

    use super::*;
    use crate::secretary::changes::Act;
    use crate::secretary::inbox::{Asked, Fold, Price};
    use crate::secretary::inbox_event::{InboxEvent, Said};
    use crate::secretary::proposal::{Draft, Reasons};
    use crate::secretary::proposer::Proposer;
    use crate::secretary::tap_answer::TapAnswer;

    fn at(minute: u32) -> Datetime {
        Datetime::new(2026, 9, 28, 9, minute, 0, 0).expect("an instant")
    }

    fn id(card: &str) -> ProposalId {
        ProposalId::new(card).expect("a name")
    }

    /// What a card asks for, before it is spelled.
    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Want {
        Note(String),
        Mail(String),
    }

    fn proposal(want: &Want, spelling: bool) -> Proposal {
        match want {
            Want::Note(words) => {
                let note = if spelling {
                    escape_markup(words).as_str().to_owned()
                } else {
                    words.clone()
                };
                let todo = "file".to_owned();
                Proposal::Changes(
                    Changeset::new("life", vec![Act::Complete { todo, note }]).expect("an act"),
                )
            }
            Want::Mail(words) => Proposal::Email(Draft {
                account: "ada@example.test".to_owned(),
                to: vec!["mira@example.test".to_owned()],
                cc: Vec::new(),
                subject: words.clone(),
                body: words.clone(),
                attachments: Vec::new(),
            }),
        }
    }

    fn event(card: &str, minute: u32, said: Said) -> InboxEvent {
        InboxEvent {
            proposal: id(card),
            at: at(minute),
            actor: Actor::new("ada").expect("a name"),
            said,
        }
    }

    fn asks(card: &str, minute: u32, want: &Want, spelling: bool) -> InboxEvent {
        let asked = Asked {
            proposer: Proposer::Secretary,
            proposal: proposal(want, spelling),
            reasons: Reasons::new(
                "It is due.",
                vec!["mail:abcdef012345".parse().expect("a ref")],
            )
            .expect("reasons"),
            asked: "proposal:default/0".parse().expect("a ref"),
            price: Price::unpriced(),
        };
        event(card, minute, Said::Asked(Box::new(asked)))
    }

    fn says_yes(card: &str, minute: u32) -> InboxEvent {
        let answer = TapAnswer::Perform {
            note: String::new(),
            always: false,
        };
        event(card, minute, Said::Tapped(answer))
    }

    fn tries(card: &str, minute: u32, attempt: u32, tried: Tried) -> InboxEvent {
        event(
            card,
            minute,
            Said::Responded(Responded::Tried { attempt, tried }),
        )
    }

    fn refuses(card: &str, minute: u32) -> InboxEvent {
        let reason = "it does not parse".to_owned();
        tries(card, minute, 1, Tried::Refused { reason })
    }

    fn rewrites(card: &str, minute: u32, by: &str) -> InboxEvent {
        let by = id(by);
        event(
            card,
            minute,
            Said::Responded(Responded::Withdrawn(Withdrawal::WrittenAgain { by })),
        )
    }

    fn want() -> impl Strategy<Value = Want> {
        prop_oneof!["[ab]".prop_map(Want::Note), "[ab]".prop_map(Want::Mail)]
    }

    fn carries(fold: &Fold, card: &str) -> bool {
        let owed = fold.get(&id(card)).expect("asked").owed("2");
        matches!(owed, Some(Work::Perform(_)))
    }

    proptest! {
        /// The box performs a card nobody tapped only when a yes was given to the same change of
        /// todos on the card before it, and asks its person for every other.
        #[test]
        fn a_yes_carries_to_the_same_change_of_todos_and_no_further(
            first in want(), second in want(), third in want(), tapped: bool,
        ) {
            let yes = tapped.then(|| says_yes("one", 2));
            let mut events = vec![asks("one", 1, &first, false)];
            events.extend(yes);
            events.extend([
                refuses("one", 3),
                asks("two", 4, &second, true),
                rewrites("one", 5, "two"),
            ]);
            let fold = Fold::of_chain(&events);
            let same = tapped && first == second && matches!(first, Want::Note(_));
            prop_assert_eq!(carries(&fold, "two"), same);
            let two = fold.get(&id("two")).expect("asked");
            prop_assert_eq!(two.turn(), if same { Turn::Box } else { Turn::Person });
            prop_assert!(!two.rewritable());

            events.extend([
                refuses("two", 6),
                asks("three", 7, &third, false),
                rewrites("two", 8, "three"),
            ]);
            prop_assert!(!carries(&Fold::of_chain(&events), "three"));
        }

        /// A fault is tried in another version than the one it was met in, and in no other case.
        #[test]
        fn a_fault_is_looked_at_once_in_each_version(
            want in want(), met in 1..3_u32, runs in 1..3_u32,
        ) {
            let fault = Tried::Fault {
                reason: "it broke".to_owned(),
                version: met.to_string(),
                noted: String::new(),
            };
            let fold = Fold::of_chain(&[
                asks("one", 1, &want, false),
                says_yes("one", 2),
                tries("one", 3, 1, fault),
            ]);
            let card = fold.get(&id("one")).expect("asked");
            let owed = card.owed(&runs.to_string());
            prop_assert_eq!(owed.is_some(), met != runs);
            let asks = matches!(owed, Some(Work::Ask(Asking::Repaired)));
            prop_assert_eq!(asks, met != runs && matches!(want, Want::Mail(_)));
        }
    }

    /// A yes is to what the card asked when it was given, at the earlier of the two clocks.
    #[test]
    fn a_yes_is_to_the_asking_it_was_given() {
        let note = |words: &str| Want::Note(words.to_owned());
        let mut events = vec![
            asks("one", 1, &note("a"), false),
            says_yes("one", 9),
            refuses("one", 3),
        ];
        let yes = |events: &[InboxEvent]| {
            let fold = Fold::of_chain(events);
            let card = fold.get(&id("one")).expect("asked");
            card.yes.as_ref().map(|yes| yes.at)
        };
        assert_eq!(yes(&events), Some(at(3)));
        events.push(asks("one", 10, &note("b"), false));
        assert_eq!(yes(&events), None);
    }
}
