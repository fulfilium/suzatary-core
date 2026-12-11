//! The groups of a chain's fold: each open todo whose term is a group, with the todos it names.

use std::collections::BTreeMap;

use suzatary_api::wire::Attachment;
use suzatary_base::term_json;
use suzatary_record::group::Group;
use suzatary_todo::wire::todo::{Entry, EntryState};

/// A group a todo may join or leave, and the act a tap on it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Chip {
    pub(crate) group: String,
    pub(crate) tap: Attachment,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Groups(BTreeMap<String, Vec<String>>);

impl Groups {
    /// The open todos of `entries` that are groups. A term that does not read back is no group.
    #[must_use]
    pub(crate) fn of(entries: &[Entry]) -> Groups {
        Groups(
            entries
                .iter()
                .filter(|e| e.state == EntryState::Open)
                .filter_map(|e| {
                    let spec = e.authored.as_ref()?.spec.as_deref()?;
                    let term = term_json::from_json(spec).ok()?;
                    let group = Group::of(&term)?;
                    let members = group.members.iter().map(|m| m.id.to_owned()).collect();
                    Some((e.todo.clone(), members))
                })
                .collect(),
        )
    }

    /// Every other group, in id order, each with the act that moves `todo` across it.
    #[must_use]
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

    /// The groups that name `todo`, in id order.
    pub(crate) fn holding<'a>(&'a self, todo: &'a str) -> impl Iterator<Item = &'a str> {
        self.0
            .iter()
            .filter(move |(_, members)| members.iter().any(|m| m == todo))
            .map(|(group, _)| group.as_str())
    }
}
