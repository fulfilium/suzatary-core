//! A todo's members, changed as one revision. A group is written as
//! [`prodrome_todo::group::Group`] writes it; a todo with a price of its own keeps bare members.

use prodrome_data::event::TodoId;
use prodrome_data::instant::FplError;
use prodrome_fpl::fpl;
use prodrome_term::term::{KernelF, Member, Term, TermF};
use prodrome_todo::group::{Edge, Group, Referent};
use suzatary_base::capability::Datetime;
use suzatary_base::refusal::{Refusal, shown};
use suzatary_record::record::{TodoEvent, is_absent};
use suzatary_record::todo::Patch;

use crate::authoring::{off_loop, respecified};
use crate::held::Held;

/// A spec as a change of its members or of its own price reads it. A group is always `Group`, so
/// its members stay members: it is never the price of a [`Composed`].
#[derive(Debug)]
pub(crate) enum Parent {
    Group(Group),
    Priced(Composed),
}

impl Parent {
    pub(crate) fn of(spec: &Term) -> Parent {
        Group::of_term(spec).map_or_else(|| Parent::Priced(Composed::of(spec)), Parent::Group)
    }

    /// The price that is the todo's own. A group has none: it reads its members.
    pub(crate) fn own(&self) -> Option<&Term> {
        match self {
            Parent::Group(_) => None,
            Parent::Priced(composed) => Some(&composed.own).filter(|own| !is_absent(own)),
        }
    }

    /// Whether a person states a number here: a price, or the judged level of a goal with links.
    pub(crate) fn states_a_number(&self) -> bool {
        match self {
            Parent::Group(group) => group.judged().is_some(),
            Parent::Priced(_) => self.own().is_some(),
        }
    }

    /// The spec with `own` as the todo's own price, beside the members it holds.
    ///
    /// # Errors
    /// A group with a judged level, or with an edge that a price of its own has no place for.
    pub(crate) fn priced(self, todo: &str, own: Term) -> Result<Term, Refusal> {
        let composed = match self {
            Parent::Priced(composed) => Composed { own, ..composed },
            Parent::Group(group) => Composed::beside(own, &group).ok_or_else(|| {
                Refusal::conflict(format!(
                    "{} is a group, and a price of its own would drop {}",
                    shown(todo),
                    match group.judged() {
                        Some(_) => "its links: set its level instead",
                        None => "the offsets and weights of its members",
                    }
                ))
            })?,
        };
        Ok(composed.spec())
    }
}

/// A spec as a parent reads it: `Mean[own, Ref(c1) × w1, …, Ref(cn) × wn]` at `p`. `own` is a
/// member of weight 1 that stands first, and FPL's `Absent` is left out; a parent of subtodos alone
/// has no `own`. Any other shape is all `own`, at p = −4. [`Parent::of`] alone reads one, off a
/// spec that is no group.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Composed {
    own: Term,
    /// With weights, in the order added.
    children: Vec<(String, u32)>,
    p: f64,
}

impl Composed {
    fn of(spec: &Term) -> Composed {
        let whole = Composed {
            own: spec.clone(),
            children: Vec::new(),
            p: fpl::PRIORITY_POWER,
        };
        match spec.out() {
            TermF::Kernel(KernelF::Mean { members, p }) => Self::mean(members, *p).unwrap_or(whole),
            _ => whole,
        }
    }

    /// An optional own term of weight 1, then bare references with whole weights, each named once.
    fn mean(members: &[Member<Term>], p: f64) -> Option<Composed> {
        let first_ref = members
            .iter()
            .position(|member| local(&member.term).is_some())
            .unwrap_or(members.len());
        let (own, refs) = members.split_at(first_ref);
        let mut children: Vec<(String, u32)> = Vec::new();
        for member in refs {
            let entity = local(&member.term)?;
            if children.iter().any(|(held, _)| held == entity) {
                return None;
            }
            children.push((entity.to_owned(), whole_weight(member.weight)?));
        }
        let own = match own {
            [] => fpl::mk_absent(),
            [only] if only.weight.total_cmp(&1.0).is_eq() => only.term.clone(),
            _ => return None,
        };
        (!children.is_empty()).then_some(Composed { own, children, p })
    }

    /// `own` beside the members of `group`, where each is a bare member of whole weight.
    fn beside(own: Term, group: &Group) -> Option<Composed> {
        if group.judged().is_some() {
            return None;
        }
        let children = group
            .edges()
            .iter()
            .map(|edge| match &edge.member {
                Referent::Here(todo) if edge.offset.total_cmp(&0.0).is_eq() => {
                    Some((todo.as_str().to_owned(), whole_weight(edge.weight)?))
                }
                Referent::Here(_) | Referent::In { .. } => None,
            })
            .collect::<Option<_>>()?;
        Some(Composed {
            own,
            children,
            p: group.exponent(),
        })
    }

    fn spec(self) -> Term {
        if self.children.is_empty() {
            return self.own;
        }
        let own = (!is_absent(&self.own)).then_some(Member {
            weight: 1.0,
            term: self.own,
        });
        let children = self.children.into_iter().map(|(entity, weight)| Member {
            weight: f64::from(weight),
            term: Term::new(TermF::Ref {
                store: None,
                entity,
            }),
        });
        Term::new(TermF::Kernel(KernelF::Mean {
            members: own.into_iter().chain(children).collect(),
            p: self.p,
        }))
    }

    fn holds(&self, todo: &str) -> bool {
        self.children.iter().any(|(held, _)| held == todo)
    }

    /// One more reference to `todo`'s weight, or the todo at weight 1.
    fn attach(&mut self, todo: &str) {
        self.children.push((todo.to_owned(), 1));
    }

    /// One less of `todo`'s weight, and the todo gone at weight 1; whether it was held.
    fn detach(&mut self, todo: &str) -> bool {
        let Some(at) = self.children.iter().position(|(held, _)| held == todo) else {
            return false;
        };
        match &mut self.children[at].1 {
            weight if *weight > 1 => *weight -= 1,
            _ => {
                self.children.remove(at);
            }
        }
        true
    }
}

/// The todo of this store a bare reference names.
fn local(term: &Term) -> Option<&str> {
    match term.out() {
        TermF::Ref {
            store: None,
            entity,
        } => Some(entity.as_str()),
        _ => None,
    }
}

/// A weight that is a whole number of references, from 1 up.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn whole_weight(weight: f64) -> Option<u32> {
    let whole =
        weight.fract().total_cmp(&0.0).is_eq() && (1.0..=f64::from(u32::MAX)).contains(&weight);
    whole.then_some(weight as u32)
}

fn edge(member: &str, weight: f64, offset: f64) -> Result<Edge, Refusal> {
    let member = TodoId::new(member).map_err(|e| Refusal::bad_request(e.to_string()))?;
    Ok(Edge {
        member: Referent::Here(member),
        weight,
        offset,
    })
}

/// `parent` with `add` attached or changed and `remove` detached, and, given a `mean`, made only
/// the mean of its members. A member `add` names with the offset it has is refused.
pub fn recompose(
    parent: &Held,
    add: &[Edge],
    remove: &[Referent],
    mean: &Patch<f64>,
    stores: &fpl::Stores,
    at: Datetime,
    actor: &str,
) -> Result<TodoEvent, Refusal> {
    let parent_id = parent.record().todo.as_str();
    if add.is_empty() && remove.is_empty() && mean.is_keep() {
        return Err(Refusal::bad_request(format!(
            "recomposing {} names no member to add or remove and no mean",
            shown(parent_id)
        )));
    }
    let spec = parent.respec(|spec| match (Parent::of(spec), mean) {
        (Parent::Group(group), Patch::Set(p)) => {
            let (kept, add) = changed(parent_id, group.edges().to_vec(), add, remove)?;
            mean_of(parent_id, *p, kept, add)
        }
        (Parent::Group(group), Patch::Keep) => regroup(parent_id, &group, add, remove),
        (Parent::Priced(composed), Patch::Set(p)) => {
            let edges = composed
                .children
                .iter()
                .map(|(member, weight)| edge(member, f64::from(*weight), 0.0))
                .collect::<Result<_, _>>()?;
            let (kept, add) = changed(parent_id, edges, add, remove)?;
            mean_of(parent_id, *p, kept, add)
        }
        (Parent::Priced(composed), Patch::Keep) => beside_price(parent_id, composed, add, remove),
    })?;
    off_loop(stores, parent_id, &spec, at)
        .map_err(|looped| format!("recomposing {} would put it {looped}", shown(parent_id)))
        .map_err(Refusal::conflict)?;
    let said = add
        .iter()
        .map(|edge| format!("+{} offset {}", edge.member, edge.offset))
        .chain(remove.iter().map(|member| format!("-{member}")))
        .chain(mean.set().map(|p| format!("mean {p}")))
        .collect::<Vec<_>>();
    respecified(
        parent.record(),
        spec,
        at,
        actor,
        &format!("items {}", said.join(" ")),
    )
}

/// The `edges` that stay once `remove` is gone, and `add` with the weight of each member that
/// stays: a member already held keeps its weight and takes the new offset.
fn changed(
    parent_id: &str,
    mut edges: Vec<Edge>,
    add: &[Edge],
    remove: &[Referent],
) -> Result<(Vec<Edge>, Vec<Edge>), Refusal> {
    for member in remove {
        let Some(at) = edges.iter().position(|held| held.member == *member) else {
            return Err(Refusal::conflict(format!(
                "{} is not a subtodo of {}",
                shown(&member.to_string()),
                shown(parent_id)
            )));
        };
        edges.remove(at);
    }
    let add: Vec<Edge> = add
        .iter()
        .map(|new| Edge {
            weight: edges
                .iter()
                .find(|held| held.member == new.member)
                .map_or(new.weight, |held| held.weight),
            ..new.clone()
        })
        .collect();
    if let Some(new) = add.iter().find(|new| edges.contains(new)) {
        return Err(Refusal::conflict(format!(
            "{} is already a subtodo of {} at offset {}",
            shown(new.member.todo().as_str()),
            shown(parent_id),
            new.offset
        )));
    }
    Ok((edges, add))
}

/// `group` with its members changed, its exponent and judged row as they were. A group left with
/// no row is fulfilled, `Flat(1.0)`: an absent term would leave its old group term in force.
fn regroup(
    parent_id: &str,
    group: &Group,
    add: &[Edge],
    remove: &[Referent],
) -> Result<Term, Refusal> {
    let (kept, add) = changed(parent_id, group.edges().to_vec(), add, remove)?;
    let made = if kept.is_empty() && group.judged().is_none() {
        if add.is_empty() {
            return fpl::mk_flat(1.0).map_err(|e| Refusal::bad_request(e.to_string()));
        }
        Group::new(group.exponent(), add)
    } else {
        group.without(remove).and_then(|kept| kept.with(add))
    };
    grouped(made)
}

/// Only the mean of `kept` and `add` at `exponent`.
fn mean_of(
    parent_id: &str,
    exponent: f64,
    kept: Vec<Edge>,
    add: Vec<Edge>,
) -> Result<Term, Refusal> {
    grouped(match (kept.is_empty(), add.is_empty()) {
        (true, true) => {
            return Err(Refusal::conflict(format!(
                "{} has no member to take a mean over",
                shown(parent_id)
            )));
        }
        (true, false) => Group::new(exponent, add),
        (false, _) => Group::new(exponent, kept).and_then(|held| held.with(add)),
    })
}

fn grouped(made: Result<Group, FplError>) -> Result<Term, Refusal> {
    made.map(|group| group.term().clone())
        .map_err(|e| Refusal::bad_request(e.to_string()))
}

/// The spec of a todo that keeps its own price, with its bare members changed. It holds no member
/// of another store: that takes a group.
fn beside_price(
    parent_id: &str,
    mut composed: Composed,
    add: &[Edge],
    remove: &[Referent],
) -> Result<Term, Refusal> {
    for member in remove {
        let detached = match member {
            Referent::Here(todo) => composed.detach(todo.as_str()),
            Referent::In { .. } => false,
        };
        if !detached {
            return Err(Refusal::conflict(format!(
                "{} is not a subtodo of {}",
                shown(&member.to_string()),
                shown(parent_id)
            )));
        }
    }
    for new in add {
        let Referent::Here(todo) = &new.member else {
            return Err(Refusal::bad_request(format!(
                "{} has a price of its own, so it holds no member of another store: \
                 give --mean to make it a group",
                shown(parent_id)
            )));
        };
        if *new != Edge::to(todo.clone()) {
            return Err(Refusal::bad_request(format!(
                "{} has a price of its own, so its members have no offset: \
                 give --mean to make it a group",
                shown(parent_id)
            )));
        }
        if composed.holds(todo.as_str()) {
            return Err(Refusal::conflict(format!(
                "{} is already a subtodo of {}",
                shown(todo.as_str()),
                shown(parent_id)
            )));
        }
        composed.attach(todo.as_str());
    }
    Ok(composed.spec())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference(todo: &str) -> Term {
        fpl::mk_ref(todo.to_owned()).expect("a ref")
    }

    fn read_back(spec: &Term) -> Term {
        match Parent::of(spec) {
            Parent::Group(group) => group.term().clone(),
            Parent::Priced(composed) => composed.spec(),
        }
    }

    #[test]
    fn a_spec_reads_back_as_itself() {
        let own = fpl::mk_flat(0.4).expect("a flat");
        let mean = |members: Vec<(f64, Term)>, p: f64| {
            let members = members
                .into_iter()
                .map(|(weight, term)| Member { weight, term })
                .collect();
            fpl::mk_mean(members, p).expect("a mean")
        };
        for spec in [
            fpl::mk_absent(),
            own.clone(),
            mean(
                vec![(1.0, own.clone()), (1.0, reference("aaa"))],
                fpl::PRIORITY_POWER,
            ),
            mean(
                vec![(1.0, reference("aaa")), (1.0, reference("bbb"))],
                fpl::PRIORITY_POWER,
            ),
            mean(
                vec![
                    (1.0, own.clone()),
                    (1.0, own.clone()),
                    (1.0, reference("aaa")),
                ],
                fpl::PRIORITY_POWER,
            ),
            mean(
                vec![(1.0, reference("aaa")), (1.0, own.clone())],
                fpl::PRIORITY_POWER,
            ),
            mean(
                vec![(2.0, own.clone()), (1.0, reference("aaa"))],
                fpl::PRIORITY_POWER,
            ),
            mean(vec![(1.0, own.clone()), (1.0, reference("aaa"))], 0.0),
            Composed {
                own: own.clone(),
                children: vec![("aaa".to_owned(), 2), ("bbb".to_owned(), 1)],
                p: 0.0,
            }
            .spec(),
        ] {
            assert_eq!(read_back(&spec), spec);
        }
    }
}
