//! The events a store's registers still hold.

use prodrome_dag::registers::{Node, fold};
use prodrome_data::fold::Product as _;
use prodrome_data::policy::Everything;
use prodrome_data::stamp::Stamp;
use prodrome_declared::{Declared, Registers};

/// The events some register of `nodes` still holds, each once, least object name first.
#[must_use]
pub fn frontier(nodes: &[Node<Declared>]) -> Vec<Declared> {
    let mut held: Vec<Stamp<Declared>> = Vec::new();
    for (_, stream) in fold(nodes).entities() {
        let registers: Registers<'_> = prodrome_dag::fold::read(stream, None, &Everything);
        held.extend(
            registers
                .registers()
                .into_iter()
                .flat_map(|slot| registers.reading(slot))
                .cloned(),
        );
    }
    held.sort_by_key(|stamp| stamp.name);
    held.dedup_by(|a, b| a.name == b.name);
    held.into_iter()
        .map(|stamp| Declared::clone(&stamp.event))
        .collect()
}
