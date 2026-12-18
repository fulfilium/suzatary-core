//! The open groups of a chain's fold.

use std::collections::BTreeMap;

use prodrome_todo::group::{Group, Referent};
use suzatary_api::wire::Attachment;
use suzatary_base::term_json;
use suzatary_todo::wire::todo::{Entry, EntryState};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Chip {
    pub(crate) group: String,
    pub(crate) tap: Attachment,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Groups(BTreeMap<String, Vec<String>>);

impl Groups {
    /// A term that does not read back is no group.
    pub(crate) fn of(entries: &[Entry]) -> Groups {
        Groups(
            entries
                .iter()
                .filter(|e| e.state == EntryState::Open)
                .filter_map(|e| {
                    let spec = e.authored.as_ref()?.spec.as_deref()?;
                    let term = term_json::from_json(spec).ok()?;
                    let group = Group::of_term(&term)?;
                    let members = group
                        .edges()
                        .iter()
                        .filter_map(|edge| match &edge.member {
                            Referent::Here(todo) => Some(todo.as_str().to_owned()),
                            Referent::In { .. } => None,
                        })
                        .collect();
                    Some((e.todo.clone(), members))
                })
                .collect(),
        )
    }

    /// Every group but `todo`, in id order.
    pub(crate) fn chips(&self, todo: &str) -> Vec<Chip> {
        self.0
            .iter()
            .filter(|(group, _)| group.as_str() != todo)
            .map(|(group, members)| Chip {
                group: group.clone(),
                tap: if members.iter().any(|m| m == todo) {
                    Attachment::Detach
                } else {
                    Attachment::Attach
                },
            })
            .collect()
    }

    pub(crate) fn holds(&self, todo: &str) -> bool {
        self.0.contains_key(todo)
    }

    /// The groups, in id order.
    pub(crate) fn ids(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    pub(crate) fn holding<'a>(&'a self, todo: &'a str) -> impl Iterator<Item = &'a str> {
        self.0
            .iter()
            .filter(move |(_, members)| members.iter().any(|m| m == todo))
            .map(|(group, _)| group.as_str())
    }
}
