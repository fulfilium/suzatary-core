//! The open groups of a chain's fold.

use std::collections::BTreeMap;

use prodrome_data::event::TodoId;
use prodrome_todo::group::{Group, Referent};
use suzatary_api::wire::Attachment;
use suzatary_base::term_json;
use suzatary_todo::one_store::{self, Top};
use suzatary_todo::wire::todo::{Entry, EntryState};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Chip {
    pub(crate) group: String,
    pub(crate) tap: Attachment,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Groups {
    members: BTreeMap<String, Vec<String>>,
    top: Top,
}

impl Groups {
    /// A term that does not read back is no group.
    pub(crate) fn of(entries: &[Entry]) -> Groups {
        let terms: Vec<(&str, _)> = entries
            .iter()
            .filter(|e| e.state == EntryState::Open)
            .filter_map(|e| {
                let spec = e.authored.as_ref()?.spec.as_deref()?;
                Some((e.todo.as_str(), term_json::from_json(spec).ok()?))
            })
            .collect();
        let members = terms
            .iter()
            .filter_map(|(todo, term)| {
                let members = Group::of_term(term)?
                    .edges()
                    .iter()
                    .filter_map(|edge| match &edge.member {
                        Referent::Here(todo) => Some(todo.as_str().to_owned()),
                        Referent::In { .. } => None,
                    })
                    .collect();
                Some(((*todo).to_owned(), members))
            })
            .collect();
        let named = one_store::groups(
            terms
                .iter()
                .filter_map(|(todo, term)| Some((TodoId::new((*todo).to_owned()).ok()?, term))),
        );
        Groups {
            members,
            top: one_store::top(&named, &one_store::HOME),
        }
    }

    /// What stands at the top of these groups.
    pub(crate) fn top(&self) -> &Top {
        &self.top
    }

    /// Every group but `todo`, in id order.
    pub(crate) fn chips(&self, todo: &str) -> Vec<Chip> {
        self.members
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

    /// What a group counts, in its own order; nothing where `group` is none.
    pub(crate) fn members(&self, group: &str) -> &[String] {
        self.members.get(group).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn holds(&self, todo: &str) -> bool {
        self.members.contains_key(todo)
    }

    /// The groups, in id order.
    pub(crate) fn ids(&self) -> impl Iterator<Item = &str> {
        self.members.keys().map(String::as_str)
    }

    pub(crate) fn holding<'a>(&'a self, todo: &'a str) -> impl Iterator<Item = &'a str> {
        self.members
            .iter()
            .filter(move |(_, members)| members.iter().any(|m| m == todo))
            .map(|(group, _)| group.as_str())
    }
}
