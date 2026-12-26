//! Generated values of this crate's names, for the laws of the crates that read them.

use prodrome_data::event::TodoId;
use proptest::prelude::*;

use crate::chains::ChainName;
use crate::conversation_id::ConversationId;
use crate::reference::{
    BatchHead, GenesisPrefix, GlobalTodo, MailHash, ProposalRef, Reference, ThreadId, TodoRef,
};
use crate::topic_target::Target;

pub fn chain() -> impl Strategy<Value = ChainName> {
    "[a-z][a-z0-9-]{0,31}".prop_map(|text| ChainName::new(text).expect("a slug"))
}

pub fn todo_id() -> impl Strategy<Value = TodoId> {
    "[a-z0-9_-]{1,40}".prop_map(|text| TodoId::new(text).expect("an id"))
}

pub fn conversation() -> impl Strategy<Value = ConversationId> {
    "[a-z0-9][a-z0-9-]{0,30}".prop_map(|text| ConversationId::new(text).expect("a slug"))
}

/// Every kind of reference, each part drawn from its whole grammar.
pub fn reference() -> impl Strategy<Value = Reference> {
    prop_oneof![
        (chain(), todo_id()).prop_map(|(chain, id)| Reference::Todo(TodoRef { chain, id })),
        ("[0-9a-f]{8,64}", todo_id()).prop_map(|(genesis, id)| Reference::Global(GlobalTodo {
            genesis: GenesisPrefix::new(genesis).expect("hex"),
            id,
        })),
        "[0-9a-f]{6,64}".prop_map(|hash| Reference::Mail {
            hash: MailHash::new(hash).expect("hex"),
        }),
        "[A-Za-z0-9._-]{1,64}".prop_map(|id| Reference::Thread {
            id: ThreadId::new(id).expect("an id"),
        }),
        (2000i32..2100, 1u32..=12, 1u32..=28).prop_map(|(y, m, d)| Reference::Briefing {
            date: chrono::NaiveDate::from_ymd_opt(y, m, d).expect("a day"),
        }),
        (conversation(), 0usize..1000).prop_map(|(conversation, index)| {
            Reference::Proposal(ProposalRef {
                conversation,
                index,
            })
        }),
        (chain(), "[0-9a-f]{8,64}").prop_map(|(chain, head)| Reference::Batch {
            chain,
            head: BatchHead::new(head).expect("hex"),
        }),
        (conversation(), 0usize..100_000, any::<bool>()).prop_map(|(conversation, turn, round)| {
            Reference::Target(if round {
                Target::Round { conversation, turn }
            } else {
                Target::Note { conversation, turn }
            })
        }),
    ]
}

/// [`reference`]s that stand whole in a sentence: prose reads a dot at an end of a thread id as
/// punctuation.
pub fn reference_in_prose() -> impl Strategy<Value = Reference> {
    reference().prop_filter("a dot at an end of the id", |r| {
        let text = r.to_string();
        !text.starts_with("thread:.") && !text.ends_with('.')
    })
}
