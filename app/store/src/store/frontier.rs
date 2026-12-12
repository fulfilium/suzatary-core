use std::collections::BTreeMap;

use prodrome_dag::registers::{Node, fold};
use prodrome_data::fold::Product as _;
use prodrome_data::policy::Everything;
use prodrome_declared::{Declared, Registers};

/// The events some register of `nodes` still holds, each once, least object name first.
#[must_use]
pub fn frontier(nodes: &[Node<Declared>]) -> Vec<Declared> {
    let mut held = BTreeMap::new();
    for (_, stream) in fold(nodes).entities() {
        let registers: Registers<'_> = prodrome_dag::fold::read(stream, None, &Everything);
        for stamp in registers
            .registers()
            .into_iter()
            .flat_map(|slot| registers.reading(slot))
        {
            held.insert(stamp.name, Declared::clone(&stamp.event));
        }
    }
    held.into_values().collect()
}
