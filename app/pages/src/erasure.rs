//! The erase list, as the conversation and the Inbox's erase card draw it.

use components::{Disclosure, Fold, label, rows};
use suzatary_memory::secretary::erasure::ErasureList;
use viewtree::{Node, view};

/// The list behind its tap. It stands after the buttons, so opening it moves neither.
pub(crate) fn fold<M: 'static>(open: Fold, body_id: String, flip: M) -> Node<M> {
    Disclosure::new("What goes and what stays", open, body_id).drawn("eraselist", flip, parts::<M>)
}

fn parts<M: 'static>() -> Vec<Node<M>> {
    (ErasureList::of_all_holders().drawn().into_iter())
        .map(|part| {
            let list = (!part.items.is_empty())
                .then(|| Node::from(rows(part.items.into_iter().map(|i| (i.clone(), label(i))))));
            view! { Div "erasepart" [ view! { P [part.head] }, list ] }
        })
        .collect()
}
