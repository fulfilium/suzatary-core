//! The inbox as a skeleton: each object's name, what it rests on and its size, with what a fold
//! of the inbox reads of it without its words.

use prodrome_data::event::{Envelope, Hash};
use serde::{Deserialize, Serialize};
use suzatary_skeleton::node::parts;
use suzatary_skeleton::skeleton_wire;
use ts_rs::TS;

use crate::secretary::inbox_event::{InboxEvent, Said};
use crate::secretary::phase::Phase;

/// What a fold of the inbox reads of an object: which proposal it is about, and for a response,
/// where it stands in the proposal's machine. The words of a card are content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "node", rename_all = "lowercase")]
pub enum InboxHeader {
    /// An object that carries no event: a genesis, a signature, a key.
    Structure { kind: String },
    /// A proposal asked.
    Asked { proposal: String },
    /// A response to a proposal.
    Responded { proposal: String, phase: Phase },
    /// The owner's tap of a proposal.
    Tapped { proposal: String },
    /// A settled proposal of a kind no build reads, removed by a migration of the stored forms.
    Removed { proposal: String },
}

skeleton_wire! {
    /// An inbox object without its literal.
    InboxNode,
    /// `GET /api/stores/inbox/skeleton?since=<heads>`: the inbox without literals.
    InboxSkeleton,
    InboxHeader,
}

/// What a fold of the inbox reads of `event`.
#[must_use]
pub fn header_of(event: &InboxEvent) -> InboxHeader {
    let proposal = event.proposal.to_string();
    match &event.said {
        Said::Asked(_) => InboxHeader::Asked { proposal },
        Said::Responded(responded) => InboxHeader::Responded {
            proposal,
            phase: responded.phase(),
        },
        Said::Tapped(_) => InboxHeader::Tapped { proposal },
        Said::Removed => InboxHeader::Removed { proposal },
    }
}

/// One inbox object's node, as the box serves it and a tab computes it: its name, what it rests
/// on, its print's size and its header.
#[must_use]
pub fn inbox_node(name: &Hash, envelope: &Envelope<InboxEvent>, size: usize) -> InboxNode {
    parts(name, envelope, size, header_of, |kind| {
        InboxHeader::Structure {
            kind: kind.to_owned(),
        }
    })
    .into()
}
