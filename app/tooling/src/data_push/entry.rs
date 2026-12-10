//! One line of `git status --porcelain=v1 -z`, and what it says about a store that is only added to.

use super::pushed::{LINES, named};
use crate::Error;

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Entry {
    index: char,
    tree: char,
    pub(super) path: String,
}

/// What a change under a store's objects is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Walk {
    /// An object added, as every store grows.
    Added,
    /// A line's object that became a husk (the lines' store keeps its words erasable), to be
    /// checked against the whole the last commit held.
    Husked,
    /// A modification or a deletion: a history rewrite, never pushed.
    Rewritten,
}

impl Entry {
    /// The entries of `status --porcelain=v1 -z --no-renames`.
    pub(super) fn parse_all(text: &str) -> Result<Vec<Entry>, Error> {
        text.split('\0')
            .filter(|record| !record.is_empty())
            .map(Entry::parse)
            .collect()
    }

    fn parse(record: &str) -> Result<Entry, Error> {
        let mut chars = record.chars();
        match (chars.next(), chars.next(), chars.next()) {
            (Some(index), Some(tree), Some(' ')) => Ok(Entry {
                index,
                tree,
                path: chars.collect(),
            }),
            _ => Err(Error::Malformed(format!(
                "git status named \"{record}\", which is not a status and a path"
            ))),
        }
    }

    /// A file git did not know, or one staged as new.
    pub(super) fn is_new(&self) -> bool {
        matches!((self.index, self.tree), ('?', '?') | ('A', ' '))
    }

    pub(super) fn walk(&self) -> Walk {
        let lines_object = named(
            self.path
                .strip_prefix(LINES)
                .and_then(|rest| rest.strip_prefix('/'))
                .unwrap_or(""),
            "objects/",
            ".py",
        );
        match (self.index, self.tree) {
            _ if self.is_new() => Walk::Added,
            (' ', 'M') | ('M', ' ' | 'M') if lines_object => Walk::Husked,
            _ => Walk::Rewritten,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(status: &str) -> Walk {
        Entry::parse(status).expect("an entry").walk()
    }

    /// A store's objects are only added: a modification or a deletion is a history rewrite, and
    /// the one change admitted is a line's object that became a husk.
    #[test]
    fn a_store_s_objects_are_only_added_but_a_line_may_become_a_husk() {
        let name = "a".repeat(64);
        assert_eq!(walk(&format!("?? inbox/objects/{name}.py")), Walk::Added);
        assert_eq!(walk(&format!("A  inbox/objects/{name}.py")), Walk::Added);
        assert_eq!(
            walk(&format!(" M inbox/objects/{name}.py")),
            Walk::Rewritten
        );
        assert_eq!(
            walk(&format!(" D inbox/objects/{name}.py")),
            Walk::Rewritten
        );
        assert_eq!(
            walk(&format!("AM inbox/objects/{name}.py")),
            Walk::Rewritten
        );
        for code in [" M", "M ", "MM"] {
            let line = format!("{code} secretary-lines/objects/{name}.py");
            assert_eq!(walk(&line), Walk::Husked, "{line}");
        }
        assert_eq!(
            walk(&format!(" D secretary-lines/objects/{name}.py")),
            Walk::Rewritten
        );
    }
}
