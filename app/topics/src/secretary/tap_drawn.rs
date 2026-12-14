//! What a card says of the owner's tap on it: a function of the taps and outcomes a replica
//! holds. The card never claims an outcome from its own tap: "sent" is drawn from a response,
//! which the card's state already reads.

use std::collections::BTreeSet;

use prodrome_data::event::Hash;
use prodrome_data::literal::Datetime;
use suzatary_inbox::secretary::inbox::{Fold, Object, ProposalId};
use suzatary_inbox::secretary::stamp::stamp;

use crate::wire::topics::{ProposalRow, TapDrawn};

/// What this device knows of its own taps beyond the objects a fold reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Here {
    /// The taps this device wrote that the box's frontier does not hold.
    pub unsent: BTreeSet<Hash>,
    /// Every tap this device wrote, whatever became of it.
    pub own: Vec<Sealed>,
}

/// A tap this device sealed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sealed {
    pub proposal: ProposalId,
    pub name: Hash,
    pub at: Datetime,
    pub door: Door,
}

/// What the box's door said of a tap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Door {
    /// Nothing refused it: the box holds it, or it waits to be posted.
    Open,
    /// The box refused it for good, in these words.
    Refused { why: String },
}

impl Here {
    /// A device that wrote no tap: what the box holds and nothing else.
    #[must_use]
    pub const fn at_the_box() -> Self {
        Self {
            unsent: BTreeSet::new(),
            own: Vec::new(),
        }
    }
}

/// The card's latest tap and where it stands, or none while no tap awaits a response. A tap
/// refused at the door stands until a later tap of the card or a response settles it.
#[must_use]
pub fn drawn(object: &Object, here: &Here) -> TapDrawn {
    if !object.reading.performs() {
        return TapDrawn::Quiet {};
    }
    let held = object
        .taps
        .iter()
        .max_by(|a, b| (a.at, &a.name).cmp(&(b.at, &b.name)));
    let newest = here
        .own
        .iter()
        .filter(|sealed| sealed.proposal == object.id)
        .max_by(|a, b| (a.at, &a.name).cmp(&(b.at, &b.name)));
    match (held, newest) {
        (
            held,
            Some(Sealed {
                at,
                name,
                door: Door::Refused { why },
                ..
            }),
        ) if held.is_none_or(|h| (h.at, &h.name) < (*at, name)) => TapDrawn::Refused {
            at: stamp(*at),
            why: why.clone(),
        },
        (Some(held), _) if here.unsent.contains(&held.name) => {
            TapDrawn::Held { at: stamp(held.at) }
        }
        (Some(held), _) => TapDrawn::AtBox { at: stamp(held.at) },
        (None, _) => TapDrawn::Quiet {},
    }
}

/// Rows the box drew, each with what only this device knows of its tap: one it holds that the box
/// does not, or one the box's door refused. Everything else is the box's word, which is never
/// behind this device's: the box drew its row from the taps and responses it holds.
#[must_use]
pub fn over(mut rows: Vec<ProposalRow>, fold: &Fold, here: &Here) -> Vec<ProposalRow> {
    for row in &mut rows {
        let object = ProposalId::new(row.proposal.as_str())
            .ok()
            .and_then(|id| fold.get(&id));
        if let Some(object) = object {
            match drawn(object, here) {
                own @ (TapDrawn::Held { .. } | TapDrawn::Refused { .. }) => row.tapped = own,
                TapDrawn::Quiet {} | TapDrawn::AtBox { .. } => {}
            }
        }
    }
    rows
}
