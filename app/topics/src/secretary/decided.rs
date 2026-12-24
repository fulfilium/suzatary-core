//! What a card says of the owner's decision on it: the journal's standing where this device holds
//! one, else what the box's own taps say.

use std::collections::BTreeMap;

use suzatary_inbox::secretary::inbox::{Fold, Object, ProposalId};

use crate::wire::topics::{CardStanding, Decided, ProposalRow};

/// The box holds a tap on the card and no response answers it: `Taken`, as the box and a replica
/// of its inbox both read it. Quiet while no tap awaits a response.
#[must_use]
pub fn drawn(object: &Object) -> Decided {
    if object.reading.performs() && !object.taps.is_empty() {
        Decided::Decided {
            standing: CardStanding::Taken {},
        }
    } else {
        Decided::Undecided {}
    }
}

/// `row` as this device's journal decides it (`own`, by proposal), and where the journal holds
/// nothing of the card, as the replica's inbox does, when this device can read it. A card that no
/// longer asks takes nothing of the journal, so it reads the same once its tap's record retires.
pub fn join(row: &mut ProposalRow, fold: Option<&Fold>, own: &BTreeMap<String, CardStanding>) {
    if let Some(standing) = own.get(&row.proposal).filter(|_| row.state.asks()) {
        row.decided = Decided::Decided {
            standing: standing.clone(),
        };
    } else if let Some(object) = fold
        .zip(ProposalId::new(row.proposal.as_str()).ok())
        .and_then(|(fold, id)| fold.get(&id))
    {
        row.decided = drawn(object);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secretary::rounds::tests::card;
    use crate::wire::topics::ProposalState;

    #[test]
    fn a_card_that_no_longer_asks_reads_the_same_with_and_without_its_tap() {
        use ProposalState as S;
        let states = [
            S::Sent,
            S::Applied,
            S::Started,
            S::Acted,
            S::Looked,
            S::Unknown,
            S::Checked,
            S::Dismissed,
            S::Superseded,
            S::Withdrawn,
            S::DoneElsewhere,
            S::Unreadable,
        ];
        let standings = [
            CardStanding::Held { until: 1 },
            CardStanding::Kept {},
            CardStanding::Unmade {},
            CardStanding::Sending {},
            CardStanding::AwaitingTrust {},
            CardStanding::Refused {
                why: "no".to_owned(),
            },
            CardStanding::Taken {},
        ];
        for state in states {
            assert!(!state.asks());
            for standing in &standings {
                let mut row = card(0, 0);
                row.state = state;
                let own = BTreeMap::from([(row.proposal.clone(), standing.clone())]);
                join(&mut row, None, &own);
                assert_eq!(row.decided, Decided::Undecided {}, "{state:?} {standing:?}");
            }
        }
    }
}
