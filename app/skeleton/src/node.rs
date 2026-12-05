//! One object as a skeleton node: what a fold reads of it without its literal.

use prodrome_data::event::{Envelope, Hash, parents_of};

/// A node's fields, which a store's node type (declared by [`crate::skeleton_wire`]) is made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parts<H> {
    pub hash: String,
    /// Its prodrome's genesis included, sorted.
    pub parents: Vec<String>,
    pub size: usize,
    pub header: H,
}

/// The node of `envelope`, named `name` and sized `size`. An object that carries an event has
/// the header `of` its event says; any other has `structure`, named by its constructor.
pub fn parts<E, H>(
    name: &Hash,
    envelope: &Envelope<E>,
    size: usize,
    of: impl FnOnce(&E) -> H,
    structure: impl FnOnce(&'static str) -> H,
) -> Parts<H> {
    Parts {
        hash: name.as_str().to_owned(),
        parents: parents_of(envelope)
            .iter()
            .map(|parent| parent.as_str().to_owned())
            .collect(),
        size,
        header: match envelope.event() {
            Some(event) => of(event),
            None => structure(constructor(envelope)),
        },
    }
}

fn constructor<E>(envelope: &Envelope<E>) -> &'static str {
    match envelope {
        Envelope::Sealed { .. } => "Sealed",
        Envelope::Woven { .. } => "Woven",
        Envelope::Genesis(_) => "Genesis",
        Envelope::Change(_) => "Change",
        Envelope::Snapshot(_) => "Snapshot",
        Envelope::Signed(_) => "Signed",
        Envelope::KeyAdded(_) => "KeyAdded",
        Envelope::KeyRevoked(_) => "KeyRevoked",
    }
}
