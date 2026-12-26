//! Why a line's words went: the owner asked, or a forgetting took the copies it caused.

use prodrome_data::event::Actor;
use serde::{Deserialize, Serialize};

use crate::secretary::holder::{Fate, Holder};
use crate::secretary::memory::FactId;

/// What an erasure does to each of [`Holder::ALL`], as said before the person confirms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErasureList {
    goes: Vec<Holder>,
    /// Each with how long its copy stays.
    stays: Vec<(Holder, &'static str)>,
}

/// A heading of the drawn list and what stands under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub head: &'static str,
    pub items: Vec<String>,
}

impl ErasureList {
    #[must_use]
    pub fn of_all_holders() -> Self {
        let (mut goes, mut stays) = (Vec::new(), Vec::new());
        for holder in Holder::ALL {
            match holder.fate() {
                Fate::Deleted => goes.push(holder),
                Fate::Remains(until) => stays.push((holder, until)),
            }
        }
        Self { goes, stays }
    }

    /// What stands under the question while the list is shut.
    #[must_use]
    pub fn short(&self) -> &'static str {
        if self.stays.is_empty() {
            "The box deletes the words now."
        } else {
            "The box deletes the words now. Some copies stay for a time."
        }
    }

    /// The whole list, as the page and the card both show it.
    #[must_use]
    pub fn drawn(&self) -> Vec<Part> {
        let goes = Part {
            head: "Deleted now, and on each device when it next syncs:",
            items: self.goes.iter().map(|h| h.name().to_owned()).collect(),
        };
        let stays = Part {
            head: "These stay:",
            items: (self.stays.iter())
                .map(|(h, until)| format!("{}, {until}", h.name()))
                .collect(),
        };
        let kept = Part {
            head: "Who said them, when, and what they referred to stay.",
            items: Vec::new(),
        };
        [goes, stays]
            .into_iter()
            .filter(|part| !part.items.is_empty())
            .chain([kept])
            .collect()
    }
}

/// Why words were erased, as the history records it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Spelled", into = "Spelled")]
pub enum Erasure {
    /// An actor the gate admitted erased them on a tap.
    Asked { by: Actor },
    /// Forgetting a fact erased the copies its remembering wrote.
    Forgot { fact: FactId },
}

impl Erasure {
    /// What an erasure does to each of [`Holder::ALL`], as a page says it before the owner
    /// confirms.
    #[must_use]
    pub fn for_good() -> String {
        let (mut deleted, mut remains) = (Vec::new(), Vec::new());
        for holder in Holder::ALL {
            match holder.fate() {
                Fate::Deleted => deleted.push(holder.name().to_owned()),
                Fate::Remains(until) => remains.push(format!("{}, {until}", holder.name())),
            }
        }
        format!(
            "Now the box deletes {}; every device forgets its copy when it next syncs. These \
             remain: {}. Who said them, when, and what they referred to stay.",
            deleted.join(", "),
            remains.join("; ")
        )
    }

    /// The sentence a reader sees in the words' place.
    #[must_use]
    pub fn sentence(&self) -> String {
        match self {
            Erasure::Asked { by } => format!(
                "{} erased these words",
                suzatary_base::spelling::capitalised(by.as_str())
            ),
            Erasure::Forgot { fact } => {
                format!("these words were erased when fact {fact} was forgotten")
            }
        }
    }
}

/// The serde spelling, which reads an actor back through its checked constructor.
#[derive(Serialize, Deserialize)]
#[serde(tag = "erasure", rename_all = "lowercase")]
enum Spelled {
    Asked { by: String },
    Forgot { fact: FactId },
}

impl From<Erasure> for Spelled {
    fn from(erasure: Erasure) -> Self {
        match erasure {
            Erasure::Asked { by } => Spelled::Asked {
                by: by.into_string(),
            },
            Erasure::Forgot { fact } => Spelled::Forgot { fact },
        }
    }
}

impl TryFrom<Spelled> for Erasure {
    type Error = String;
    fn try_from(spelled: Spelled) -> Result<Self, String> {
        Ok(match spelled {
            Spelled::Asked { by } => Erasure::Asked {
                by: Actor::new(by).map_err(|failed| failed.to_string())?,
            },
            Spelled::Forgot { fact } => Erasure::Forgot { fact },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Law: each holder stands once in the list, on the side its fate says, and once as drawn.
    #[test]
    fn the_erase_list_holds_every_holder_once() {
        let list = ErasureList::of_all_holders();
        let drawn: Vec<String> = list.drawn().into_iter().flat_map(|p| p.items).collect();
        assert_eq!(drawn.len(), Holder::ALL.len());
        for holder in Holder::ALL {
            let goes = list.goes.iter().filter(|h| **h == holder).count();
            let stays: Vec<_> = (list.stays.iter())
                .filter(|(h, _)| *h == holder)
                .map(|(_, until)| *until)
                .collect();
            let (wanted, line) = match holder.fate() {
                Fate::Deleted => ((1, vec![]), holder.name().to_owned()),
                Fate::Remains(until) => ((0, vec![until]), format!("{}, {until}", holder.name())),
            };
            assert_eq!((goes, stays), wanted, "{holder:?}");
            assert_eq!(drawn.iter().filter(|d| **d == line).count(), 1, "{line}");
        }
    }
}
