//! The groups of one store's todos, named by one store, as the library's `Groups` reads them.
//! The library names a todo by its store; a reading of one store's todos holds no other, so the
//! name only has to be the same in the groups it builds and in each question it asks.

use prodrome_data::event::TodoId;
use prodrome_fpl::fpl::{Prodrome, Stores};
use prodrome_reading::groups::{Groups, Located, Root};
use prodrome_term::term::{KernelF, Term, TermF};
use prodrome_todo::group::Referent;
use suzatary_base::tree::Sections;
use suzatary_record::record::Entry;

/// The store that a reading of one store's todos names it by.
pub const HOME: Prodrome = Prodrome::Legacy;

/// The todo `id` of the one store of [`groups`].
#[must_use]
pub fn at(id: &TodoId) -> Located {
    (HOME, id.clone())
}

/// The term in force of `entry`, read at the instant its store was read: the last piece of its
/// function. A record written with no term adds no piece, so the term of an earlier record stays
/// in force. Every reader asks whether a todo is a group of this term, never of a record's.
#[must_use]
pub fn in_force(entry: &Entry) -> &Term {
    match entry.spec().out() {
        TermF::Kernel(KernelF::Piecewise(schedule)) => schedule.last(),
        TermF::Kernel(_) | TermF::Ref { .. } | TermF::Call { .. } => entry.spec(),
    }
}

/// The groups among `terms`, the terms in force of the todos of one store.
pub fn groups<'a>(terms: impl IntoIterator<Item = (TodoId, &'a Term)>) -> Groups {
    Groups::of(
        &Stores::new(),
        terms.into_iter().map(|(id, term)| (at(&id), term)),
    )
}

/// The sections of a list whose groups are `groups`, from [`groups`]: the todos the root names,
/// in the order of its edges and each once, or each root where there are several.
#[must_use]
pub fn sections(groups: &Groups) -> Sections {
    match groups.root(&HOME) {
        Root::Missing => Sections::Missing,
        Root::Several(roots) => Sections::Several(roots),
        Root::One(root) => {
            let mut order: Vec<TodoId> = Vec::new();
            let edges = groups
                .group(&at(&root))
                .map_or(&[][..], |group| group.edges());
            for edge in edges {
                if let Referent::Here(todo) = &edge.member
                    && !order.contains(todo)
                {
                    order.push(todo.clone());
                }
            }
            Sections::One { root, order }
        }
    }
}

/// Every group of `groups`, from [`groups`], once, depth first: a root, then each group it names
/// in the order of its edges, and so on down. A store with no root has them in id order.
#[must_use]
pub fn walked(groups: &Groups) -> Vec<TodoId> {
    let roots = match groups.root(&HOME) {
        Root::One(root) => vec![root],
        Root::Several(roots) => roots,
        Root::Missing => return groups.nodes().map(|(_, id)| id.clone()).collect(),
    };
    let mut seen = Vec::new();
    for root in roots {
        descend(groups, root, &mut seen);
    }
    seen
}

fn descend(groups: &Groups, id: TodoId, seen: &mut Vec<TodoId>) {
    let Some(group) = groups.group(&at(&id)) else {
        return;
    };
    if seen.contains(&id) {
        return;
    }
    seen.push(id);
    for edge in group.edges() {
        if let Referent::Here(todo) = &edge.member {
            descend(groups, todo.clone(), seen);
        }
    }
}
