use std::collections::BTreeMap;

use serde::Deserialize;
use suzatary_base::reference::Reference;
use suzatary_todo::wire::todo::EntryState;
use suzatary_topics::wire::topics::ProposalRow;
use ts_rs::TS;
use viewtree::{Node, view};

use crate::places::linked;

/// A todo as the tab's fold holds it, by todo id.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
pub(crate) struct Titled {
    pub(crate) title: String,
    #[ts(type = "\"open\" | \"completed\" | \"cancelled\"")]
    pub(crate) state: EntryState,
}

/// The todos the host holds. The reading is the host's, so a page opens no read per reference.
pub(crate) type Titles = BTreeMap<String, Titled>;

/// What a page holds that can name a reference: the host's todos and the cards on the page.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Names<'a> {
    todos: &'a Titles,
    /// One conversation's cards, as its page holds them.
    cards: Option<(&'a str, &'a [ProposalRow])>,
}

static NOTHING_T: Titles = Titles::new();

impl<'a> Names<'a> {
    pub(crate) const NOTHING: Names<'static> = Names {
        todos: &NOTHING_T,
        cards: None,
    };

    #[must_use]
    pub(crate) const fn of(todos: &'a Titles, cards: Option<(&'a str, &'a [ProposalRow])>) -> Self {
        Names { todos, cards }
    }
}

/// How a todo stands, where the reading says it is not open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Standing {
    Open,
    Done,
    Cancelled,
}

/// What a reference reads as on this page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Named<'a> {
    Titled { words: &'a str, standing: Standing },
    NotHeld { text: String },
}

impl<'a> Named<'a> {
    #[must_use]
    pub(crate) fn of(r: &Reference, held: Names<'a>) -> Named<'a> {
        let titled = |words, standing| Named::Titled { words, standing };
        let found = match r {
            Reference::Todo(todo) => held.todos.get(todo.id.as_str()).map(|t| {
                titled(
                    t.title.as_str(),
                    match t.state {
                        EntryState::Open => Standing::Open,
                        EntryState::Completed => Standing::Done,
                        EntryState::Cancelled => Standing::Cancelled,
                    },
                )
            }),
            Reference::Proposal(p) => held.cards.and_then(|(conversation, rows)| {
                (conversation == p.conversation.as_str())
                    .then(|| rows.iter().find(|row| row.index == p.index))
                    .flatten()
                    .map(|row| titled(row.card.title.as_str(), Standing::Open))
            }),
            Reference::Global(_)
            | Reference::Mail { .. }
            | Reference::Thread { .. }
            | Reference::Briefing { .. }
            | Reference::Batch { .. }
            | Reference::Target(_) => None,
        };
        found.unwrap_or_else(|| Named::NotHeld {
            text: r.to_string(),
        })
    }
}

/// `r` as a link of `class` to its own place, reading as what it names. The words are text, never
/// markup, and never decide where the link goes.
#[must_use]
pub(crate) fn link<M>(r: &Reference, class: &str, held: Names<'_>) -> Node<M> {
    let named = Named::of(r, held);
    let (label, state): (String, Option<&str>) = match &named {
        Named::Titled { words, standing } => (
            (*words).to_owned(),
            match standing {
                Standing::Open => None,
                Standing::Done => Some(", done"),
                Standing::Cancelled => Some(", cancelled"),
            },
        ),
        Named::NotHeld { text } => (text.clone(), None),
    };
    let class = format!("{class} ref-{}", r.scheme());
    let inner: Vec<Node<M>> = vec![
        view! { Span "reflabel" [label] },
        state.map_or_else(
            || viewtree::node::text(""),
            |s| view! { Span "refstate" [s] },
        ),
    ];
    match linked(r) {
        Some(href) => {
            view! { A {viewtree::Attr::Class => class, viewtree::Attr::Href => href} [inner] }
        }
        None => view! { Span {viewtree::Attr::Class => class} [inner] },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles() -> Titles {
        let mut t = Titles::new();
        t.insert(
            "x".to_owned(),
            Titled {
                title: "<b>todo:life/y</b>".to_owned(),
                state: EntryState::Completed,
            },
        );
        t
    }

    /// A title is words: it holds no markup, and where the link goes is the reference's.
    #[test]
    fn a_title_never_moves_the_link() {
        let r: Reference = "todo:life/x".parse().expect("a reference");
        let t = titles();
        let drawn = format!("{:?}", link::<()>(&r, "reflink", Names::of(&t, None)));
        assert!(drawn.contains("#/todo/x"), "{drawn}");
        assert!(drawn.contains("<b>todo:life/y</b>"), "{drawn}");
        assert!(!drawn.contains("#/todo/y"), "{drawn}");
        let words = drawn.find("<b>todo:life/y</b>").expect("the title");
        assert!(
            drawn[words..].contains(", done"),
            "the standing is words after the title: {drawn}"
        );
    }

    /// A reference to what the page does not hold reads as its own text.
    #[test]
    fn what_is_not_held_reads_as_its_text() {
        let r: Reference = "todo:life/z".parse().expect("a reference");
        assert_eq!(
            Named::of(&r, Names::NOTHING),
            Named::NotHeld {
                text: "todo:life/z".to_owned()
            }
        );
    }
}
