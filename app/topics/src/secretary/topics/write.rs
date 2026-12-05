//! What the owner asks of the topic stores, before any event is made of it.

use prodrome_data::literal::Datetime;
use suzatary_base::topic_target::Target;

use crate::secretary::topics::provenance::Owner;
use crate::secretary::topics::reading::{AliasEvent, MembershipEvent, Reading};
use crate::secretary::topics::topic::Topic;

/// An owner's write. A tab keeps it until the box holds its events, so a later epoch of the
/// stores plans it again over its own reading.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Write {
    Add { target: Target, topic: Topic },
    Remove { target: Target, topic: Topic },
    Rename { from: Topic, to: Topic },
}

/// The events of one write, for the store they belong to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Planned {
    Memberships(Vec<MembershipEvent>),
    Aliases(Vec<AliasEvent>),
}

impl Write {
    /// The events that make `reading` hold this write, none where it already does.
    #[must_use]
    pub fn plan(&self, reading: &Reading, at: Datetime, by: &Owner) -> Planned {
        match self {
            Write::Add { target, topic } => {
                Planned::Memberships(reading.add(target, topic, at, by).into_iter().collect())
            }
            Write::Remove { target, topic } => {
                Planned::Memberships(reading.remove(target, topic, at, by))
            }
            Write::Rename { from, to } => Planned::Aliases(reading.rename(from, to, at, by)),
        }
    }
}
