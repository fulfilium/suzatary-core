//! The inbox's admission rule for what a tab posts: the owner's tap, and nothing else.
//!
//! The shared rule has proved the poster's actor and a signature of a key the history trusts for
//! it. The root key performs no card that sends mail: sending stays the owner's tap on a device.
//! Every refusal here is for good.

use std::collections::BTreeMap;

use prodrome_dag::dag::Dag;
use prodrome_data::change::Change;
use prodrome_data::event::Hash;
use prodrome_data::sign::PublicKey;
use suzatary_signatures::signatures::Seat;
use suzatary_store::admission::{Admission, Inadmissible, Post};

use crate::secretary::inbox::ProposalId;
use crate::secretary::inbox_event::{InboxEvent, Said};
use crate::secretary::sending::{OPERATOR_MAY_NOT_SEND, Sending};

/// What the box says of a device's write that is no tap.
pub const ONLY_THE_BOX_ASKS: &str = "a tab taps a proposal; the box alone asks and answers";
/// What the box says of a tap on a card that it never asked.
pub const NOT_HELD: &str = "this proposal is not one the box holds";

/// What each proposal the box holds does when it is performed.
pub type Cards = BTreeMap<ProposalId, Sending>;

/// The cards that `history` asks.
#[must_use]
pub fn cards(history: &Dag<InboxEvent>) -> Cards {
    history
        .objects()
        .values()
        .filter_map(|object| object.event())
        .filter_map(|event| match &event.said {
            Said::Asked(asked) => Some((event.proposal.clone(), Sending::of(&asked.proposal))),
            Said::Responded(_) | Said::Tapped(_) | Said::Removed => None,
        })
        .collect()
}

/// Whether the box, holding `now`, takes `event` signed from `by`; else the words of its refusal.
///
/// What the writer had seen decides nothing: a proposal never changes. What a settled card still
/// allows is the executor's to say.
///
/// # Errors
/// The words of the refusal, which is for good.
pub fn judge(event: &InboxEvent, by: Seat, now: &Cards) -> Result<(), &'static str> {
    let Said::Tapped(answer) = &event.said else {
        return Err(ONLY_THE_BOX_ASKS);
    };
    let Some(sending) = now.get(&event.proposal) else {
        return Err(NOT_HELD);
    };
    if answer.performs() && !sending.performed_from(by) {
        return Err(OPERATOR_MAY_NOT_SEND);
    }
    Ok(())
}

#[derive(Debug, Clone, Copy)]
pub enum InboxRule {}

impl Admission for InboxRule {
    type Schema = InboxEvent;
    type Beside = ();
    type Held<'e> = Cards;
    /// The deployment's root key.
    type World = PublicKey;

    fn held(history: &Dag<InboxEvent>) -> Cards {
        cards(history)
    }

    fn refuses(change: &Change<InboxEvent>, post: &Post<'_, '_, Self>) -> Option<Inadmissible> {
        let by = if post.signers.contains(post.world) {
            Seat::Operator
        } else {
            Seat::Device
        };
        judge(&change.event, by, post.held)
            .err()
            .map(Inadmissible::finally)
    }

    fn take(_: &mut Cards, _: &Hash, _: &Change<InboxEvent>) {}
}
