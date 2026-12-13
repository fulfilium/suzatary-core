//! The items of a release: the todos whose completions its spec averages.

use std::collections::BTreeSet;

use prodrome_data::event::TodoId;
use prodrome_data::instant::{FplError, instant_of};
use prodrome_data::literal::Datetime;
use prodrome_term::fpl::{mk_absent, mk_after, mk_flat, mk_mean};
use prodrome_term::term::{KernelF, Member, Term, TermF};
use prodrome_todo::group::ALL_OF;

/// Why a revision of a release's items is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ItemsError {
    /// It names nothing to add or remove.
    #[error("revising the items names no item to add or remove")]
    Nothing,
    /// An item to add is one already.
    #[error("{0} is already an item")]
    Held(TodoId),
    /// An item to remove is not one.
    #[error("{0} is not an item")]
    NotHeld(TodoId),
}

/// The todos a release counts, in id order. A release's spec is the mean of one `After` per item:
/// 0 until the item is completed and 1 after, whatever the item's own term says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Items(BTreeSet<TodoId>);

impl Items {
    /// The items `spec` names: the events of its `After`s, anywhere in it.
    #[must_use]
    pub fn of(spec: &Term) -> Items {
        spec.cata(|layer: TermF<BTreeSet<String>>| match layer {
            TermF::Kernel(KernelF::After { event, .. }) => BTreeSet::from([event]),
            other => other.children().into_iter().flatten().cloned().collect(),
        })
        .into_iter()
        .filter_map(|id| TodoId::new(id).ok())
        .collect()
    }

    /// Whether `todo` is one.
    #[must_use]
    pub fn contains(&self, todo: &TodoId) -> bool {
        self.0.contains(todo)
    }

    /// The todos, in id order.
    pub fn iter(&self) -> impl Iterator<Item = &TodoId> {
        self.0.iter()
    }

    /// These items with `add` in and `remove` out.
    ///
    /// # Errors
    /// An empty revision, an item to add that is one, or an item to remove that is not.
    pub fn revised(mut self, add: &[TodoId], remove: &[TodoId]) -> Result<Items, ItemsError> {
        if add.is_empty() && remove.is_empty() {
            return Err(ItemsError::Nothing);
        }
        for todo in remove {
            if !self.0.remove(todo) {
                return Err(ItemsError::NotHeld(todo.clone()));
            }
        }
        for todo in add {
            if !self.0.insert(todo.clone()) {
                return Err(ItemsError::Held(todo.clone()));
            }
        }
        Ok(self)
    }

    /// The spec that counts these items, each completion read against `anchor`; no price at all
    /// when there is no item.
    ///
    /// # Errors
    /// A term the language refuses.
    pub fn term(&self, anchor: Datetime) -> Result<Term, FplError> {
        let members = self
            .0
            .iter()
            .map(|todo| {
                Ok(Member {
                    weight: 1.0,
                    term: mk_after(
                        todo.as_str().to_owned(),
                        instant_of(anchor),
                        mk_flat(1.0)?,
                        mk_flat(0.0)?,
                        None,
                    )?,
                })
            })
            .collect::<Result<Vec<_>, FplError>>()?;
        if members.is_empty() {
            return Ok(mk_absent());
        }
        mk_mean(members, ALL_OF)
    }
}

impl FromIterator<TodoId> for Items {
    fn from_iter<I: IntoIterator<Item = TodoId>>(todos: I) -> Items {
        Items(todos.into_iter().collect())
    }
}
