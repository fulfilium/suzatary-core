//! The inbox the stores' tests file proposals into: an in-memory store and a proposal to tap.

use prodrome_data::event::Actor;
use prodrome_data::literal::Datetime;

use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::proposal::{Draft, Proposal, Reasons};
use suzatary_stores::stores::InMemory;

/// The inbox, in memory.
pub(crate) type Memory = InMemory<suzatary_inbox::secretary::inbox_event::InboxEvent>;

pub(crate) fn now() -> Datetime {
    Datetime::new(2026, 9, 28, 9, 0, 0, 0).expect("an instant")
}

fn proposal(n: usize) -> Proposal {
    Proposal::Email(Draft {
        account: "ada@example.com".to_owned(),
        to: vec!["mira@example.com".to_owned()],
        cc: Vec::new(),
        subject: format!("proposal {n}"),
        body: "Thursday works.".to_owned(),
        attachments: Vec::new(),
    })
}

pub(crate) fn filed(memory: &Memory, n: usize) -> ProposalId {
    file(memory, n, proposal(n))
}

pub(crate) fn file(memory: &Memory, n: usize, proposal: Proposal) -> ProposalId {
    let asked = inbox::Asked {
        proposer: suzatary_inbox::secretary::proposer::Proposer::Secretary,
        proposal,
        reasons: Reasons::new(
            "she asked",
            vec!["mail:abcdef012345".parse().expect("a ref")],
        )
        .expect("reasons"),
        asked: format!("proposal:default/{n}").parse().expect("a ref"),
        price: inbox::Price::unpriced(),
    };
    let by = Actor::new("assistant").expect("an actor");
    inbox::ask(memory, asked, &by, now()).expect("filed")
}
