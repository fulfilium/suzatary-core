//! What one calibration of a group changed, as the group's own history says it.

use prodrome_todo::group::{Group, Referent};

/// One field of a group that a later term of it states otherwise.
#[derive(Debug, Clone, PartialEq)]
pub enum Change<'a> {
    Exponent {
        was: f64,
        now: f64,
    },
    Weight {
        member: &'a Referent,
        was: f64,
        now: f64,
    },
    Offset {
        member: &'a Referent,
        was: f64,
        now: f64,
    },
}

/// What `before` changes in calibration to become `after`: the exponent, and the weight and the
/// offset of each member both hold. A member one holds and the other does not is a change of
/// membership, which the term's own diff shows.
#[must_use]
pub fn between<'a>(before: &Group, after: &'a Group) -> Vec<Change<'a>> {
    let exponent = before
        .exponent()
        .total_cmp(&after.exponent())
        .is_ne()
        .then_some(Change::Exponent {
            was: before.exponent(),
            now: after.exponent(),
        });
    let members = after.edges().iter().filter_map(|now| {
        let was = before.edges().iter().find(|was| was.member == now.member)?;
        let weight = was
            .weight
            .total_cmp(&now.weight)
            .is_ne()
            .then_some(Change::Weight {
                member: &now.member,
                was: was.weight,
                now: now.weight,
            });
        let offset = was
            .offset
            .total_cmp(&now.offset)
            .is_ne()
            .then_some(Change::Offset {
                member: &now.member,
                was: was.offset,
                now: now.offset,
            });
        Some(weight.into_iter().chain(offset))
    });
    exponent.into_iter().chain(members.flatten()).collect()
}

impl Change<'_> {
    /// The field the change is of, as a history line names it, the member as `name` does.
    #[must_use]
    pub fn field(&self, name: &dyn Fn(&str) -> String) -> String {
        match self {
            Change::Exponent { .. } => "how hard the lowest part pulls".to_owned(),
            Change::Weight { member, .. } => {
                format!("how much {} counts", name(&member.to_string()))
            }
            Change::Offset { member, .. } => {
                format!("how far {} is held back", name(&member.to_string()))
            }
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
            Change::Weight { member, .. } | Change::Offset { member, .. } => {
                matches!(member, Referent::Here(here) if here.as_str() == todo)
            }
        }
    }
}

/// The offset 0 is the term with no `Offset`, which a history line calls `none`.
fn offset(delta: f64) -> String {
    if delta.total_cmp(&0.0).is_eq() {
        "none".to_owned()
    } else {
        delta.to_string()
    }
}
