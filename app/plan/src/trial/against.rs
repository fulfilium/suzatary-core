//! A reader's order of ten or so todos, and how many pairs of it each reading orders the same way.

use std::collections::BTreeMap;
use std::fmt;

use prodrome_data::event::TodoId;
use thiserror::Error;

/// A line of the reader's file that does not name a todo to order.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum Refused {
    #[error("line {0}: not an open todo of the store")]
    NotOpen(usize),
    #[error("line {0}: the todo is already on an earlier line")]
    Twice(usize),
}

/// The open todos of a store in the order a reader gave them, one id to a line, most urgent first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reader(Vec<TodoId>);

impl Reader {
    /// The ids of `text`, one to a line and blank lines skipped, each one that `open` holds.
    pub fn parse(text: &str, open: impl Fn(&TodoId) -> bool) -> Result<Reader, Refused> {
        let mut ids: Vec<TodoId> = Vec::new();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let id = TodoId::new(line)
                .ok()
                .filter(|id| open(id))
                .ok_or(Refused::NotOpen(index + 1))?;
            if ids.contains(&id) {
                return Err(Refused::Twice(index + 1));
            }
            ids.push(id);
        }
        Ok(Reader(ids))
    }

    /// The pairs of the reader's order that `places` orders the same way: both todos have a place,
    /// and the earlier one in the file has the lower.
    pub(super) fn agreeing<P: Ord>(&self, places: &BTreeMap<&TodoId, P>) -> usize {
        self.0
            .iter()
            .enumerate()
            .flat_map(|(at, first)| self.0[at + 1..].iter().map(move |second| (first, second)))
            .filter(|(first, second)| matches!((places.get(first), places.get(second)), (Some(a), Some(b)) if a < b))
            .count()
    }

    fn pairs(&self) -> usize {
        self.0.len() * self.0.len().saturating_sub(1) / 2
    }
}

/// The pairs of a reader's order that each of three orders keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Agreement {
    pub pairs: usize,
    pub today: usize,
    pub links: usize,
    pub filed: usize,
}

impl Agreement {
    pub(super) fn of(
        reader: &Reader,
        today: &BTreeMap<&TodoId, usize>,
        links: &BTreeMap<&TodoId, usize>,
        filed: &BTreeMap<&TodoId, usize>,
    ) -> Agreement {
        Agreement {
            pairs: reader.pairs(),
            today: reader.agreeing(today),
            links: reader.agreeing(links),
            filed: reader.agreeing(filed),
        }
    }
}

impl fmt::Display for Agreement {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Agreement {
            pairs,
            today,
            links,
            filed,
        } = self;
        write!(
            out,
            "pairs in the reader's order, of {pairs}: today {today}, links {links}, by date filed {filed}"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(name: &str) -> TodoId {
        TodoId::new(name).expect("an id")
    }

    #[test]
    fn a_reversed_order_agrees_on_no_pair_and_the_same_on_all() {
        let names = ["a", "b", "c", "d"];
        let ids: Vec<TodoId> = names.iter().map(|name| id(name)).collect();
        let reader = Reader::parse("a\nb\n\nc\nd\n", |id| ids.contains(id)).expect("a reader");
        let forward: BTreeMap<&TodoId, usize> = ids.iter().zip(0..).collect();
        let backward: BTreeMap<&TodoId, usize> = ids.iter().rev().zip(0..).collect();
        let partial: BTreeMap<&TodoId, usize> = ids.iter().take(3).zip(0..).collect();
        assert_eq!(reader.pairs(), 6);
        assert_eq!(reader.agreeing(&forward), 6);
        assert_eq!(reader.agreeing(&backward), 0);
        assert_eq!(reader.agreeing(&partial), 3);
    }

    #[test]
    fn a_line_that_is_not_open_or_comes_twice_is_refused_by_its_number() {
        let (a, b) = (id("a"), id("b"));
        let open = |id: &TodoId| *id == a || *id == b;
        assert_eq!(Reader::parse("a\n\nz\n", open), Err(Refused::NotOpen(3)));
        assert_eq!(Reader::parse("a\nb\na\n", open), Err(Refused::Twice(3)));
    }
}
