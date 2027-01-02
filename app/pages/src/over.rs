//! How a card stands in a conversation, and which cards stand together. Nothing here changes a card: a conversation is
//! a record, and this only says how much room each card of it takes.

use suzatary_inbox::wire::inbox::CodingSession;
use suzatary_topics::wire::topics::{ProposalRow, ProposalState};

/// Whether a card still concerns the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lies {
    /// It waits for an answer, or still offers one.
    Whole,
    /// It is over: one line.
    Over,
    /// It is over and nobody answered it: taken back, replaced, or done another way.
    TakenBack,
}

/// A card on its way is still `Standing` here, so it is whole.
#[must_use]
pub(crate) fn lies(row: &ProposalRow) -> Lies {
    match row.state {
        ProposalState::Standing
        | ProposalState::Failed
        | ProposalState::Refused
        | ProposalState::Unfinished => Lies::Whole,
        ProposalState::Started => match &row.coding {
            // A session that runs or has reported can still be dropped.
            None | Some(CodingSession::Fired { .. } | CodingSession::Reported { .. }) => {
                Lies::Whole
            }
            Some(CodingSession::Merged { .. } | CodingSession::Dropped { .. }) => Lies::Over,
        },
        ProposalState::Sent
        | ProposalState::Applied
        | ProposalState::Acted
        | ProposalState::Looked
        | ProposalState::Unknown
        | ProposalState::Checked
        | ProposalState::Dismissed
        | ProposalState::Unreadable => Lies::Over,
        ProposalState::Superseded | ProposalState::Withdrawn | ProposalState::DoneElsewhere => {
            Lies::TakenBack
        }
    }
}

/// One round as the conversation draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Round<W, C> {
    /// What draws the message.
    pub(crate) message: W,
    /// Whether it says anything besides its cards.
    pub(crate) says: bool,
    pub(crate) cards: Vec<C>,
}

/// A round that says nothing hands its cards to the message before it, so cards with nothing between them stand in one
/// message. A message of cards alone takes the name of its newest round, which loading older ones leaves alone.
#[must_use]
pub(crate) fn joined<W, C>(rounds: impl IntoIterator<Item = Round<W, C>>) -> Vec<Round<W, C>> {
    let mut out: Vec<Round<W, C>> = Vec::new();
    for round in rounds {
        match out.last_mut() {
            Some(last) if !round.says => {
                if !last.says && !round.cards.is_empty() {
                    last.message = round.message;
                }
                last.cards.extend(round.cards);
            }
            Some(_) | None => out.push(round),
        }
    }
    out
}

/// The cards of one message in order, neighbours that are all `taken_back` together. A slice of two or more is a run.
pub(crate) fn runs<C>(cards: &[C], taken_back: impl Fn(&C) -> bool) -> impl Iterator<Item = &[C]> {
    cards.chunk_by(move |a, b| taken_back(a) && taken_back(b))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::{Round, joined, runs};

    proptest! {
        /// The runs put end to end are the cards in order, only taken back ones share a run, no two runs could be one,
        /// and no message after the first says nothing.
        #[test]
        fn the_joining_keeps_the_cards(
            rounds in proptest::collection::vec(
                (any::<bool>(), proptest::collection::vec(any::<bool>(), 0..5)),
                0..12,
            ),
        ) {
            let mut next = 0;
            let rounds: Vec<Round<usize, (usize, bool)>> = rounds
                .into_iter()
                .enumerate()
                .map(|(message, (says, cards))| Round {
                    message,
                    says,
                    cards: cards.into_iter().map(|taken| {
                        next += 1;
                        (next, taken)
                    }).collect(),
                })
                .collect();
            let given: Vec<_> = rounds.iter().flat_map(|r| r.cards.clone()).collect();
            let messages = joined(rounds);
            let mut drawn = Vec::new();
            for (n, message) in messages.iter().enumerate() {
                prop_assert!(n == 0 || message.says);
                let found: Vec<_> = runs(&message.cards, |c| c.1).collect();
                for run in &found {
                    prop_assert!(run.len() == 1 || run.iter().all(|c| c.1));
                    drawn.extend_from_slice(run);
                }
                for pair in found.windows(2) {
                    prop_assert!(!(pair[0].iter().all(|c| c.1) && pair[1].iter().all(|c| c.1)));
                }
            }
            prop_assert_eq!(drawn, given);
        }
    }
}
