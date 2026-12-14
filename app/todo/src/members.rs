//! A todo's members, changed as one revision. A group is written as
//! [`prodrome_todo::group::Group`] writes it; a todo with a price of its own keeps bare members.

use prodrome_data::event::TodoId;
use prodrome_fpl::fpl;
use prodrome_term::term::Term;
use prodrome_todo::group::{Edge, Group, Referent};
use suzatary_base::capability::Datetime;
use suzatary_base::refusal::{Refusal, shown};
use suzatary_record::group::Group as Read;
use suzatary_record::record::{Authored, TodoEvent};
use suzatary_record::todo::Patch;

use crate::authoring::{Composed, off_loop, respecified};

/// What a revision of members starts from.
enum Parent {
    Group { exponent: f64, edges: Vec<Edge> },
    Priced(Composed),
}

impl Parent {
    fn of(spec: &Term) -> Result<Parent, Refusal> {
        let Some(read) = Read::of(spec) else {
            return Ok(Parent::Priced(Composed::of(spec)));
        };
        let edges = read
            .members
            .iter()
            .map(|member| edge(member.id, member.weight, member.offset.unwrap_or(0.0)))
            .collect::<Result<_, _>>()?;
        Ok(Parent::Group {
            exponent: read.exponent,
            edges,
        })
    }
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
    parent: &Authored,
    add: &[Edge],
    remove: &[String],
    mean: &Patch<f64>,
    stores: &fpl::Stores,
    at: Datetime,
    actor: &str,
) -> Result<TodoEvent, Refusal> {
    let parent_id = parent.todo.as_str();
    if add.is_empty() && remove.is_empty() && mean.is_keep() {
        return Err(Refusal::bad_request(format!(
            "recomposing {} names no member to add or remove and no mean",
            shown(parent_id)
        )));
    }
    let spec = match (Parent::of(&parent.payload.spec)?, mean) {
        (Parent::Group { exponent, edges }, mean) => {
            let exponent = mean.set().copied().unwrap_or(exponent);
            regroup(parent_id, exponent, edges, add, remove, mean)?
        }
        (Parent::Priced(composed), Patch::Set(p)) => {
            let edges = composed
                .children
                .iter()
                .map(|(member, weight)| edge(member, f64::from(*weight), 0.0))
                .collect::<Result<_, _>>()?;
            regroup(parent_id, *p, edges, add, remove, mean)?
        }
        (Parent::Priced(composed), Patch::Keep) => beside_price(parent_id, composed, add, remove)?,
    };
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
        parent,
        spec,
        at,
        actor,
        &format!("items {}", said.join(" ")),
    )
}

/// The group over `edges` at `exponent` once `remove` is gone and `add` is in, in the order the
/// members were added. A member already held keeps its weight and takes the new offset. A group left with no member is no price at all, unless a mean was asked.
fn regroup(
    parent_id: &str,
    exponent: f64,
    mut edges: Vec<Edge>,
    add: &[Edge],
    remove: &[String],
    mean: &Patch<f64>,
) -> Result<Term, Refusal> {
    for member in remove {
        let Some(at) = edges
            .iter()
            .position(|held| held.member.todo().as_str() == member)
        else {
            return Err(Refusal::conflict(format!(
                "{} is not a subtodo of {}",
                shown(member),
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
    for new in &add {
        if edges.contains(new) {
            return Err(Refusal::conflict(format!(
                "{} is already a subtodo of {} at offset {}",
                shown(new.member.todo().as_str()),
                shown(parent_id),
                new.offset
            )));
        }
    }
    let group = match (edges.is_empty(), add.is_empty()) {
        (true, true) => {
            return match mean {
                Patch::Set(_) => Err(Refusal::conflict(format!(
                    "{} has no member to take a mean over",
                    shown(parent_id)
                ))),
                Patch::Keep => Ok(fpl::mk_absent()),
            };
        }
        (true, false) => Group::new(exponent, add),
        (false, _) => Group::new(exponent, edges).and_then(|held| held.with(add)),
    };
    group
        .map(|group| group.term().clone())
        .map_err(|e| Refusal::bad_request(e.to_string()))
}

/// The spec of a todo that keeps its own price, with its bare members changed.
fn beside_price(
    parent_id: &str,
    mut composed: Composed,
    add: &[Edge],
    remove: &[String],
) -> Result<Term, Refusal> {
    for member in remove {
        if !composed.detach(member) {
            return Err(Refusal::conflict(format!(
                "{} is not a subtodo of {}",
                shown(member),
                shown(parent_id)
            )));
        }
    }
    for new in add {
        let member = new.member.todo().as_str();
        if *new != Edge::to(new.member.todo().clone()) {
            return Err(Refusal::bad_request(format!(
                "{} has a price of its own, so its members have no offset: \
                 give --mean to make it a group",
                shown(parent_id)
            )));
        }
        if composed.holds(member) {
            return Err(Refusal::conflict(format!(
                "{} is already a subtodo of {}",
                shown(member),
                shown(parent_id)
            )));
        }
        composed.attach(member);
    }
    Ok(composed.spec())
}
