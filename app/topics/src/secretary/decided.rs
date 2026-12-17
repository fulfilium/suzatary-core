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
/// nothing of the card, as the replica's inbox does, when this device can read it.
pub fn join(row: &mut ProposalRow, fold: Option<&Fold>, own: &BTreeMap<String, CardStanding>) {
    if let Some(standing) = own.get(&row.proposal) {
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
