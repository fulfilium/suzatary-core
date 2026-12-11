//! The laws every part obeys, as checks a part's standing test runs over its own views.

use viewtree::node::{Element, Listener};
use viewtree::{Attr, Node, Painter};

use crate::choice::Choice;
use crate::component::Component;

/// Every element of `node`, in document order.
fn elements<M>(node: &Node<M>, into: &mut Vec<ElementInfo>) {
    match node {
        Node::Element(e) => {
            into.push(ElementInfo::of(e));
            for kid in e.kids.nodes() {
                elements(kid, into);
            }
        }
        Node::Lazy(l) => elements(&l.draw(), into),
        Node::Text(..) | Node::Foreign(..) | Node::Block(..) => {}
    }
}

struct ElementInfo {
    class: String,
    selected: Option<String>,
    clickable: bool,
    handlers: usize,
}

impl ElementInfo {
    fn of<M>(e: &Element<M>) -> Self {
        let attr = |a: Attr| {
            e.attrs
                .iter()
                .find(|(b, _)| *b == a)
                .map(|(_, v)| v.clone())
        };
        Self {
            class: attr(Attr::Class).unwrap_or_default(),
            selected: attr(Attr::AriaSelected),
            clickable: !e.on.is_empty()
                || (e.tag == viewtree::Tag::A && attr(Attr::Href).is_some()),
            handlers: e.on.len(),
        }
    }
}

/// Law 1: the draw is idempotent. A second view of one `(State, Lent)` diffs to no patch.
pub fn draw_is_idempotent<'a, C: Component>(state: &C::State, lent: C::Lent<'a>)
where
    C::Lent<'a>: Copy,
{
    let (mut painter, _) = Painter::start(C::view(state, lent));
    let again = painter.paint(C::view(state, lent));
    assert!(again.is_empty(), "a second view painted {again:?}");
}

/// Law 2: the events are closed. Each click handler of the view yields an event that `step` takes,
/// and the answers are returned, one list for each handler, for the part's own assertions.
pub fn events_are_taken<'a, C: Component>(state: &C::State, lent: C::Lent<'a>) -> Vec<Vec<C::Out>>
where
    C::State: Clone,
    C::Lent<'a>: Copy,
{
    let mut events = Vec::new();
    clicks(&C::view(state, lent), &mut events);
    events
        .into_iter()
        .map(|ev| C::step(&mut state.clone(), lent, ev))
        .collect()
}

fn clicks<M: Clone>(node: &Node<M>, into: &mut Vec<M>) {
    match node {
        Node::Element(e) => {
            for l in &e.on {
                if let Listener::Click(m) = l {
                    into.push(m.clone());
                }
            }
            for kid in e.kids.nodes() {
                clicks(kid, into);
            }
        }
        Node::Lazy(l) => clicks(&l.draw(), into),
        Node::Text(..) | Node::Foreign(..) | Node::Block(..) => {}
    }
}

/// Law 3: the thumb size. Everything that takes a tap, a handler or a link, carries the `tap` class,
/// whose one rule sets `min-height: var(--tap)`.
pub fn thumb_size<M>(node: &Node<M>) {
    let mut all = Vec::new();
    elements(node, &mut all);
    for e in all.iter().filter(|e| e.clickable) {
        assert!(
            e.class.split_whitespace().any(|c| c == "tap"),
            "a node with {} handlers has class {:?}, not `tap`",
            e.handlers,
            e.class
        );
    }
}

/// The `Required` law: when the chosen value is among the options, exactly one option is lit, and a
/// pick of it emits nothing.
pub fn required_is_lit_once<T: Clone + PartialEq>(choice: &Choice<T>, chosen: &T) {
    let view = Choice::view(&(), choice);
    let mut all = Vec::new();
    elements(&view, &mut all);
    let lit = all
        .iter()
        .filter(|e| e.selected.as_deref() == Some("true"))
        .count();
    assert_eq!(lit, 1, "{lit} options are lit");
    assert!(
        Choice::step(&mut (), choice, crate::choice::Pick(chosen.clone())).is_empty(),
        "a pick of the chosen emitted something"
    );
}
