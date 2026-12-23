//! The tap's rule: a proposal the inbox reads as standing is performed when the owner taps it,
//! under the inbox's `Decision`, and its response recorded as an object of the inbox.
//!
//! The one rule of the box whose effect is outward (a send, a sign-in, a write the box makes on
//! the owner's say), so its witness is a [`Tap`], which only the gate mints: an engine holds no such
//! rule, and the box can only PROPOSE what this rule performs.

use prodrome_data::literal::Datetime;

use crate::secretary::inbox::{Object, ProposalId};
use crate::secretary::inbox_reading::Reading;
use crate::secretary::responded::Responded;
use suzatary_signatures::signatures::Tap;
use suzatary_triage::rule::{Named, ReadingName, Rule};

#[derive(Debug, Clone, Copy)]
pub struct Tapped {
    /// When it is asked; an act's code past its expiry stands again.
    pub now: Datetime,
}

/// A proposal is named by its id and its state register's maximal writes.
impl Named for Object {
    fn name(&self) -> ReadingName {
        ReadingName::of(
            std::iter::once(self.id.as_str().to_owned()).chain(
                self.reading
                    .answers()
                    .into_iter()
                    .map(|answer| answer.name.to_hex()),
            ),
        )
    }
}

impl Rule for Tapped {
    type Key = ProposalId;
    type Reading = Object;
    type Witness = Tap;

    fn name(&self) -> &'static str {
        "tap"
    }

    /// While nothing answered it, its last try sent nothing, or its act's code went stale:
    /// anything else already holds the response this rule would record, and a conflict holds
    /// two.
    fn holds(&self, object: &Object) -> bool {
        match &object.reading {
            Reading::Standing => true,
            Reading::One(answer) => match &answer.response {
                Responded::Tried { tried, .. } => {
                    answer.response.performs() || tried.stale(self.now)
                }
                Responded::Done(_)
                | Responded::Looked(_)
                | Responded::Checked(_)
                | Responded::Dismissed { .. }
                | Responded::Withdrawn(_) => false,
            },
            Reading::Conflict(_) | Reading::Unreadable(_) => false,
        }
    }
}
