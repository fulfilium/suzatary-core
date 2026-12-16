//! What an entity of a todo store is, read once from its record.

use prodrome_term::term::Term;

use prodrome_todo::group::Group;

/// The kind of a record that is a situation.
pub const SITUATION: &str = "situation";

/// What an entity of a todo store is, read from its record's kind and its term in force.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A fact with a level: the record's kind is `situation`, whatever its term.
    Situation,
    /// It holds situations and components: any other kind, whose term is a group.
    Component,
    /// Everything else: a todo.
    Action,
}

impl Role {
    /// The kind decides first and the term in force second (`suzatary_todo::one_store::in_force`), so each
    /// entity has exactly one role.
    #[must_use]
    pub fn of(kind: &str, term: &Term) -> Role {
        if kind == SITUATION {
            Role::Situation
        } else if Group::of_term(term).is_some() {
            Role::Component
        } else {
            Role::Action
        }
    }
}
