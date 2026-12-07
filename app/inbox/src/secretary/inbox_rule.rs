//! The inbox's admission rule for what a tab posts: the owner's tap, and nothing else.
//!
//! The shared rule has proved the poster's actor and a signature of a key the history trusts for
//! it. This rule takes only a change that says `Tapped`, of a proposal the store holds, and
//! refuses the perform of a card that sends mail when the root key signed it, because sending
//! stays the owner's tap on a device. A tab never asks or answers: every other kind of change
//! is the box's own write, which the door refuses for good.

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
use crate::secretary::tap_answer::TapAnswer;

#[derive(Debug, Clone, Copy)]
pub enum InboxRule {}

impl Admission for InboxRule {
    type Schema = InboxEvent;
    type Beside = ();
    /// What each proposal the store holds does when it is performed.
    type Held<'e> = BTreeMap<ProposalId, Sending>;
    /// The deployment's root key.
    type World = PublicKey;

    fn held(history: &Dag<InboxEvent>) -> Self::Held<'_> {
        history
            .objects()
            .values()
            .filter_map(|object| object.event())
            .filter_map(|event| match &event.said {
                Said::Asked(asked) => Some((event.proposal.clone(), Sending::of(&asked.proposal))),
                Said::Responded(_) | Said::Tapped(_) => None,
            })
            .collect()
    }

    fn refuses(change: &Change<InboxEvent>, post: &Post<'_, '_, Self>) -> Option<Inadmissible> {
        let event = &change.event;
        let Said::Tapped(answer) = &event.said else {
            return Some(Inadmissible::finally(
                "a tab taps a proposal; the box alone asks and answers",
            ));
        };
        let Some(sending) = post.held.get(&event.proposal) else {
            return Some(Inadmissible::finally(
                "this proposal is not one the box holds",
            ));
        };
        match answer {
            TapAnswer::Perform { .. } => post
                .signers
                .iter()
                .any(|key| !sending.performed_from(Seat::of_signer(key, post.world)))
                .then(|| Inadmissible::finally(OPERATOR_MAY_NOT_SEND)),
            TapAnswer::Dismiss { .. } | TapAnswer::Drop { .. } | TapAnswer::Check => None,
        }
    }

    fn take(_: &mut Self::Held<'_>, _: &Hash, _: &Change<InboxEvent>) {}
}
