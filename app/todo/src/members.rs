//! A todo's members, changed as one revision. A group is written as
//! [`prodrome_todo::group::Group`] writes it; a todo with a price of its own keeps bare members.

use prodrome_data::event::TodoId;
use prodrome_fpl::fpl;
use prodrome_term::term::Term;
use prodrome_todo::group::{Edge, Group, Referent};
use suzatary_base::capability::Datetime;
use suzatary_base::refusal::{Refusal, shown};
use suzatary_record::record::TodoEvent;
use suzatary_record::todo::Patch;

use crate::authoring::{Composed, off_loop, respecified};
use crate::held::Held;

/// What a revision of members starts from.
enum Parent {
    Group { exponent: f64, edges: Vec<Edge> },
    Priced(Composed),
}

impl Parent {
    fn of(spec: &Term) -> Parent {
        match Group::of_term(spec) {
            Some(group) => Parent::Group {
                exponent: group.exponent(),
                edges: group.edges().to_vec(),
            },
            None => Parent::Priced(Composed::of(spec)),
        }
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
        (Parent::Group { exponent, edges }, mean) => {
            let exponent = mean.set().copied().unwrap_or(exponent);
            regroup(parent_id, exponent, edges, add, remove, mean)
        }
        (Parent::Priced(composed), Patch::Set(p)) => {
            let edges = composed
                .children
                .iter()
                .map(|(member, weight)| edge(member, f64::from(*weight), 0.0))
                .collect::<Result<_, _>>()?;
            regroup(parent_id, *p, edges, add, remove, mean)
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

/// The group over `edges` at `exponent` once `remove` is gone and `add` is in, in the order the
/// members were added. A member already held keeps its weight and takes the new offset. A group left with no member is fulfilled, `Flat(1.0)`: an absent term would leave its old group term in force.
fn regroup(
    parent_id: &str,
    exponent: f64,
    mut edges: Vec<Edge>,
    add: &[Edge],
    remove: &[Referent],
    mean: &Patch<f64>,
) -> Result<Term, Refusal> {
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
                Patch::Keep => fpl::mk_flat(1.0).map_err(|e| Refusal::bad_request(e.to_string())),
            };
        }
        (true, false) => Group::new(exponent, add),
        (false, _) => Group::new(exponent, edges).and_then(|held| held.with(add)),
    };
    group
        .map(|group| group.term().clone())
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
