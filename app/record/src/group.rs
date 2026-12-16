//! A group: a todo whose term is a mean over references to its members. The rule in words and
//! the changes of calibration between two terms are read from the term, never written by hand.

use std::collections::BTreeSet;

use prodrome_data::event::TodoId;
use prodrome_fpl::fpl::{self, Prodrome, Stores};
use prodrome_reading::groups::{Groups, Located, Root};
use prodrome_term::term::{KernelF, Term, TermF};
use prodrome_todo::group::Referent;
use suzatary_base::tree::Sections;

use crate::record::Entry;

/// A member of a group: the todo, its weight, and the offset the term puts on it. A `Mean` states
/// the weight.
#[derive(Debug, Clone, PartialEq)]
pub struct Member<'a> {
    pub id: &'a str,
    pub weight: f64,
    pub offset: Option<f64>,
}

/// A `Mean` of one or more references into its own store,
/// each bare or under an `Offset`, and nothing else; `exponent` is the power of its mean.
#[derive(Debug, Clone, PartialEq)]
pub struct Group<'a> {
    pub exponent: f64,
    /// In the order the term first names them.
    pub members: Vec<Member<'a>>,
}

/// What one calibration of a group changed, as the group's own history says it.
#[derive(Debug, Clone, PartialEq)]
pub enum Change<'a> {
    Exponent {
        was: f64,
        now: f64,
    },
    Weight {
        member: &'a str,
        was: f64,
        now: f64,
    },
    Offset {
        member: &'a str,
        was: Option<f64>,
        now: Option<f64>,
    },
}

impl<'a> Group<'a> {
    #[must_use]
    pub fn of(term: &'a Term) -> Option<Group<'a>> {
        let TermF::Kernel(KernelF::Mean { members, p }) = term.out() else {
            return None;
        };
        let mut held: Vec<Member<'a>> = Vec::new();
        for member in members {
            let (id, offset) = reference(&member.term)?;
            if held.iter().any(|held| held.id == id) {
                return None;
            }
            held.push(Member {
                id,
                weight: member.weight,
                offset,
            });
        }
        (!held.is_empty()).then_some(Group {
            exponent: *p,
            members: held,
        })
    }

    /// The rule in plain words: the group's strictness and its members on the first line, then
    /// a line for each member whose weight or offset is not the default, naming the member as
    /// `name` does.
    #[must_use]
    pub fn rule(&self, name: &dyn Fn(&str) -> String) -> Vec<String> {
        std::iter::once(self.line())
            .chain(self.members.iter().filter_map(|member| member.says(name)))
            .collect()
    }

    /// The first line of [`Group::rule`].
    #[must_use]
    pub fn line(&self) -> String {
        let names: Vec<String> = self
            .members
            .iter()
            .map(|member| {
                if member.weight.total_cmp(&1.0).is_eq() {
                    member.id.to_owned()
                } else {
                    format!("{} ×{}", member.id, member.weight)
                }
            })
            .collect();
        format!("{}: {}", strictness(self.exponent), names.join(", "))
    }

    /// What `self` changes in calibration to become `now`: the exponent, and the weight and the
    /// offset of each member both hold. A member one holds and the other does not is a change
    /// of membership, which the term's own diff shows.
    #[must_use]
    pub fn changes(&self, now: &Group<'a>) -> Vec<Change<'a>> {
        let exponent = self
            .exponent
            .total_cmp(&now.exponent)
            .is_ne()
            .then_some(Change::Exponent {
                was: self.exponent,
                now: now.exponent,
            });
        let members = now.members.iter().filter_map(|after| {
            let before = self.members.iter().find(|before| before.id == after.id)?;
            let weight = before
                .weight
                .total_cmp(&after.weight)
                .is_ne()
                .then_some(Change::Weight {
                    member: after.id,
                    was: before.weight,
                    now: after.weight,
                });
            let offset = (before.offset != after.offset).then_some(Change::Offset {
                member: after.id,
                was: before.offset,
                now: after.offset,
            });
            Some(weight.into_iter().chain(offset))
        });
        exponent.into_iter().chain(members.flatten()).collect()
    }
}

impl Member<'_> {
    fn says(&self, name: &dyn Fn(&str) -> String) -> Option<String> {
        let weight = self
            .weight
            .total_cmp(&1.0)
            .is_ne()
            .then(|| format!("weight {}", self.weight));
        let offset = self
            .offset
            .filter(|delta| delta.total_cmp(&0.0).is_ne())
            .map(|delta| {
                if delta > 0.0 {
                    format!("matters little: cannot pull the group below {delta}")
                } else {
                    format!("is never met in full: reads at most {}", 1.0 + delta)
                }
            });
        let said: Vec<String> = weight.into_iter().chain(offset).collect();
        (!said.is_empty()).then(|| format!("{}: {}", name(self.id), said.join("; ")))
    }
}

impl Change<'_> {
    /// The field the change is of, as a history line names it, the member as `name` does.
    #[must_use]
    pub fn field(&self, name: &dyn Fn(&str) -> String) -> String {
        match self {
            Change::Exponent { .. } => "exponent".to_owned(),
            Change::Weight { member, .. } => format!("weight of {}", name(member)),
            Change::Offset { member, .. } => format!("offset of {}", name(member)),
        }
    }

    #[must_use]
    pub fn was(&self) -> String {
        match self {
            Change::Exponent { was, .. } | Change::Weight { was, .. } => was.to_string(),
            Change::Offset { was, .. } => offset(*was),
        }
    }

    #[must_use]
    pub fn now(&self) -> String {
        match self {
            Change::Exponent { now, .. } | Change::Weight { now, .. } => now.to_string(),
            Change::Offset { now, .. } => offset(*now),
        }
    }

    /// Whether a member's own history shows it: a change of the exponent moves every member,
    /// and a change of a member's weight or offset moves that member.
    #[must_use]
    pub fn moves(&self, todo: &str) -> bool {
        match self {
            Change::Exponent { .. } => true,
            Change::Weight { member, .. } | Change::Offset { member, .. } => *member == todo,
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

/// The one group that no group names, the root of a store's groups. Two or more such groups give no
/// root, and neither do none.
#[must_use]
pub fn root_of<'g, 'a: 'g>(
    groups: impl Iterator<Item = (&'a str, &'g Group<'a>)> + Clone,
) -> Option<&'a str> {
    let named: BTreeSet<&str> = groups
        .clone()
        .flat_map(|(_, group)| group.members.iter().map(|member| member.id))
        .collect();
    let mut unnamed = groups.map(|(id, _)| id).filter(|id| !named.contains(id));
    match (unnamed.next(), unnamed.next()) {
        (Some(root), None) => Some(root),
        (None | Some(_), _) => None,
    }
}

/// The store that a reading of one store's todos names it by. Such a reading holds no other store,
/// so the name only has to be the same in the groups it builds and in each question it asks.
pub const HOME: Prodrome = Prodrome::Legacy;

/// The todo `id` of the one store of [`of_one_store`].
#[must_use]
pub fn at(id: &TodoId) -> Located {
    (HOME, id.clone())
}

/// The groups among `terms`, the terms in force of the todos of one store.
pub fn of_one_store<'a>(terms: impl IntoIterator<Item = (TodoId, &'a Term)>) -> Groups {
    Groups::of(
        &Stores::new(),
        terms.into_iter().map(|(id, term)| (at(&id), term)),
    )
}

/// The sections of a list whose groups are `groups`, from [`of_one_store`]: the todos the root
/// names, in the order of its edges and each once, or each root where there are several.
#[must_use]
pub fn sections_of(groups: &Groups) -> Sections {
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

/// Every group of `groups`, from [`of_one_store`], once, depth first: a root, then each group it
/// names in the order of its edges, and so on down. A store with no root has them in id order.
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

fn offset(delta: Option<f64>) -> String {
    delta.map_or_else(|| "none".to_owned(), |delta| delta.to_string())
}

/// The todo of its own store a member term names, and the offset the term puts on it.
#[must_use]
pub fn reference(term: &Term) -> Option<(&str, Option<f64>)> {
    match term.out() {
        TermF::Ref {
            store: None,
            entity,
        } => Some((entity.as_str(), None)),
        TermF::Kernel(KernelF::Offset { delta, term }) => match term.out() {
            TermF::Ref {
                store: None,
                entity,
            } => Some((entity.as_str(), Some(*delta))),
            _ => None,
        },
        _ => None,
    }
}

/// The word for a group's exponent. A group is "all of" its members at the strictness a parent
/// takes its subtodos at; any other exponent is shown as the number beside its word.
fn strictness(exponent: f64) -> String {
    if exponent.total_cmp(&fpl::PRIORITY_POWER).is_eq() {
        return "all of".to_owned();
    }
    let word = if exponent < fpl::PRIORITY_POWER {
        "the worst member decides"
    } else if exponent < 0.0 {
        "mostly the worst member"
    } else if exponent.total_cmp(&0.0).is_eq() {
        "members balance, the geometric mean"
    } else if exponent < 1.0 {
        "members nearly average"
    } else if exponent.total_cmp(&1.0).is_eq() {
        "members average"
    } else {
        "the best member counts most"
    };
    format!("{word} (exponent {exponent})")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference(entity: &str) -> Term {
        Term::new(TermF::Ref {
            store: None,
            entity: entity.to_owned(),
        })
    }

    fn mean(members: Vec<(f64, Term)>, p: f64) -> Term {
        let members = members
            .into_iter()
            .map(|(weight, term)| prodrome_term::term::Member { weight, term })
            .collect();
        Term::new(TermF::Kernel(KernelF::Mean { members, p }))
    }

    fn rule(term: &Term) -> Vec<String> {
        Group::of(term)
            .expect("a group")
            .rule(&|id| id.to_uppercase())
    }

    #[test]
    fn a_strict_group_is_all_of_its_members() {
        let term = mean(
            vec![(1.0, reference("a")), (1.0, reference("b"))],
            fpl::PRIORITY_POWER,
        );
        assert_eq!(rule(&term), ["all of: a, b"]);
    }

    #[test]
    fn an_averaging_group_says_its_exponent() {
        let term = mean(vec![(1.0, reference("a")), (1.0, reference("b"))], 1.0);
        assert_eq!(rule(&term), ["members average (exponent 1): a, b"]);
    }

    #[test]
    fn a_weighted_group_says_each_weight_and_offset() {
        let slight = Term::new(TermF::Kernel(KernelF::Offset {
            delta: 0.8,
            term: reference("c"),
        }));
        let term = mean(
            vec![(2.0, reference("a")), (1.0, reference("b")), (1.0, slight)],
            fpl::PRIORITY_POWER,
        );
        assert_eq!(
            rule(&term),
            [
                "all of: a ×2, b, c",
                "A: weight 2",
                "C: matters little: cannot pull the group below 0.8",
            ]
        );
    }
}
