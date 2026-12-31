//! Rows with the words that stand where there are none, and the row whose button asks the box.

use std::collections::BTreeMap;
use std::convert::Infallible;

use components::{Answered, Empty, Sentence, Title, item, list, rows};
use viewtree::Attr::Class;
use viewtree::gap::Mark;
use viewtree::optic::All;
use viewtree::{Node, view};

use crate::pending::Pending;

/// The keyed rows in a box of `class`, or the library's empty words where there are none. The
/// library draws those words only from a list, so an empty one is drawn for them.
pub(crate) fn listed<M: Clone + 'static>(
    class: &'static str,
    keyed: Vec<(String, Node<M>)>,
    empty: impl Into<Empty<M>>,
) -> Node<M> {
    let body = if keyed.is_empty() {
        list(
            &All::<BTreeMap<u8, u8>>::new(),
            &BTreeMap::new(),
            Answered::In,
            0,
            "",
            empty,
            &(),
            |_, _, _, ()| viewtree::node::text::<Infallible>(""),
            |_| String::new(),
            |_, never| match never {},
        )
    } else {
        rows(keyed).into()
    };
    view! { Div {Class => class} [body] }
}

/// A row whose button asks `act`, drawn from where that ask stands: none where the button is not
/// offered. While the box has not answered, `doing` stands in the facts' place and the button's
/// room stays.
pub(crate) fn asking<M: Clone + 'static>(
    title: &str,
    facts: Vec<Sentence>,
    standing: Option<Pending>,
    label: &str,
    doing: &str,
    act: M,
) -> Node<M> {
    let row = |facts: Vec<Sentence>| item::<M>(Title::new(title).facts(facts));
    match standing {
        None => row(facts).draw(Mark::Quiet),
        Some(Pending::Quiet) => row(facts).press(label, act).draw(Mark::Quiet),
        Some(Pending::Waiting) => row(vec![doing.into()]).spent(label).draw(Mark::Quiet),
        Some(Pending::Refused { e }) => row(facts)
            .press(label, act)
            .draw(Mark::Refused { words: &e }),
    }
}
