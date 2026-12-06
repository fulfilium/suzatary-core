//! What a reading of a skeleton is made of: the literal of every node a fold reads, or the nodes
//! whose literal is not held. A reading never reads part (LAZYSYNC §5).

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::Hash;
use suzatary_store::replica::held::Node as _;

use crate::prints::Prints;
use crate::replica::Skeletal;

/// What a reading of a skeleton answers.
#[derive(Debug, Clone, PartialEq)]
pub enum Standing<'r, H> {
    /// Each node a fold reads, with its literal: what the box's whole pull holds at the same
    /// skeleton.
    Whole(Vec<(&'r Hash, &'r str)>),
    /// The nodes a fold reads whose literals are not held.
    Fetching(Vec<&'r Skeletal<H>>),
}

/// The reading of `nodes`, of which a fold reads those `read` accepts, over the literals `prints`
/// holds.
#[must_use]
pub fn standing<'r, H: Clone>(
    nodes: impl IntoIterator<Item = &'r Skeletal<H>>,
    prints: &'r Prints,
    read: impl Fn(&H) -> bool,
) -> Standing<'r, H> {
    let mut whole = Vec::new();
    let mut lacking = Vec::new();
    for node in nodes.into_iter().filter(|node| read(node.header())) {
        match prints.get(node.name()) {
            Some(literal) => whole.push((node.name(), literal)),
            None => lacking.push(node),
        }
    }
    if lacking.is_empty() {
        Standing::Whole(whole)
    } else {
        Standing::Fetching(lacking)
    }
}

/// The members of `group` that no other member rests on, through whatever objects lie between.
#[must_use]
pub fn above<'a, H: Clone>(
    nodes: &BTreeMap<&'a Hash, &'a Skeletal<H>>,
    group: &BTreeSet<&'a Hash>,
) -> BTreeSet<&'a Hash> {
    let mut below: BTreeSet<&Hash> = BTreeSet::new();
    for name in group {
        let mut seen: BTreeSet<&Hash> = BTreeSet::new();
        let mut left = parents(nodes, name);
        while let Some(at) = left.pop() {
            if !seen.insert(at) {
                continue;
            }
            if group.contains(at) {
                below.insert(at);
            }
            left.extend(parents(nodes, at));
        }
    }
    group.difference(&below).copied().collect()
}

fn parents<'a, H: Clone>(
    nodes: &BTreeMap<&'a Hash, &'a Skeletal<H>>,
    name: &Hash,
) -> Vec<&'a Hash> {
    nodes
        .get(name)
        .into_iter()
        .flat_map(|node| node.rests_on())
        .collect()
}
