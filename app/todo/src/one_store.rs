//! The groups of one store's todos, named by one store, as the library's `Groups` reads them.
//! The library names a todo by its store; a reading of one store's todos holds no other, so the
//! name only has to be the same in the groups it builds and in each question it asks.

use std::collections::BTreeMap;

use prodrome_dag::policy::Policy;
use prodrome_data::event::{Hash, TodoId};
use prodrome_data::instant::instant_of;
use prodrome_data::policy::{Standing, Untrusted};
use prodrome_data::schema::Schema;
use prodrome_fpl::fpl::{Prodrome, Stores};
use prodrome_reading::fold;
use prodrome_reading::groups::{Groups, Located, Root};
use prodrome_term::term::{KernelF, Term, TermF};
use prodrome_todo::group::Referent;
use serde::Serialize;
use suzatary_base::capability::Datetime;
use suzatary_record::record::{Entry, Node, TodoEvent};

use crate::work;

/// The store that a reading of one store's todos names it by.
pub const HOME: Prodrome = Prodrome::Legacy;

/// The todo `id` of the one store of [`groups`].
#[must_use]
pub fn at(id: &TodoId) -> Located {
    (HOME, id.clone())
}

/// A store's policy with every write it does not confirm a claim, content records included:
/// what the store confirms.
pub struct Believing<'a, P>(pub &'a P);

impl<E: Schema, P: Policy<E>> Policy<E> for Believing<'_, P> {
    fn standing(&self, object: &Hash, event: &E) -> Standing {
        if self.0.confirms(object, event) {
            Standing::Binds
        } else {
            Standing::Claims
        }
    }
}

/// [`Believing`], with a write that judges no level a claim: what the store holds somebody to.
struct Judging<'a, P>(Believing<'a, P>);

impl<P: Policy<TodoEvent>> Policy<TodoEvent> for Judging<'_, P> {
    fn standing(&self, object: &Hash, event: &TodoEvent) -> Standing {
        if work::bookkeeping(event) {
            Standing::Claims
        } else {
            self.0.standing(object, event)
        }
    }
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

/// When the level in force of each todo of `nodes` was last judged: the latest write of its spec
/// that no later one replaces. A record written with no term judges no level, and neither does a
/// write that only says what explains one.
#[must_use]
pub fn judged(nodes: &[Node], at: Datetime, untrusted: &Untrusted) -> BTreeMap<TodoId, Datetime> {
    let folded = prodrome_dag::registers::fold(nodes);
    let now = Some(instant_of(at));
    folded
        .prodromes()
        .values()
        .flatten()
        .filter_map(|(todo, stream)| {
            let registers = fold::read(stream, now, &Judging(Believing(untrusted)));
            let writes = registers.spec_writes();
            let latest = writes.iter().map(|stamp| stamp.event.header.at).max()?;
            Some((todo.clone(), latest))
        })
        .collect()
}

/// The groups among `terms`, the terms in force of the todos of one store.
pub fn groups<'a>(terms: impl IntoIterator<Item = (TodoId, &'a Term)>) -> Groups {
    Groups::of(
        &Stores::new(),
        terms.into_iter().map(|(id, term)| (at(&id), term)),
    )
}

/// What stands at the top of one store's groups. The library's `Root` says `Missing` both for a
/// store with no group and for one whose every group another names; only the second is a fault.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Top {
    /// The store has no group, so it has no plan.
    #[default]
    NoGoals,
    /// The one group that no group names: what the store's todos are ranked against.
    One(TodoId),
    Unranked(Unranked),
}

/// Why a store with groups ranks none of its todos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", content = "goals")]
pub enum Unranked {
    /// The groups that no group names, two or more, in id order.
    Several(#[serde(serialize_with = "spelled")] Vec<TodoId>),
    /// Every group is named by a group, so none is at the top. All of them, in id order.
    Circle(#[serde(serialize_with = "spelled")] Vec<TodoId>),
}

fn spelled<S: serde::Serializer>(ids: &[TodoId], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(ids.iter().map(TodoId::as_str))
}

impl Unranked {
    /// What a person reads, each goal by `title`.
    #[must_use]
    pub fn sentence(&self, title: impl Fn(&TodoId) -> String) -> String {
        let listed = |goals: &[TodoId]| goals.iter().map(&title).collect::<Vec<_>>().join(", ");
        match self {
            Unranked::Several(goals) => format!(
                "Nothing is ranked: these goals each stand at the top: {}. Put all but one of \
                 them under another.",
                listed(goals)
            ),
            Unranked::Circle(goals) => format!(
                "Nothing is ranked: each of these goals stands under another, so none stands at \
                 the top: {}. Take one of them out from under the others.",
                listed(goals)
            ),
        }
    }
}

/// What stands at the top of `groups`, the groups of the one store `store`.
#[must_use]
pub fn top(groups: &Groups, store: &Prodrome) -> Top {
    match groups.root(store) {
        Root::One(root) => Top::One(root),
        Root::Several(goals) => Top::Unranked(Unranked::Several(goals)),
        Root::Missing => {
            let goals: Vec<TodoId> = groups.nodes().map(|(_, id)| id.clone()).collect();
            if goals.is_empty() {
                Top::NoGoals
            } else {
                Top::Unranked(Unranked::Circle(goals))
            }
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
