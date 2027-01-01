//! The row whose button asks the box.

use components::{Sentence, Title, item};
use viewtree::Node;
use viewtree::gap::Mark;

use crate::pending::Pending;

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
