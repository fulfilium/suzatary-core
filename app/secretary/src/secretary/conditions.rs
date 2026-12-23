//! The rows a reporter owns follow what it read: a row is open exactly while its condition is
//! broken. [`writes`] is that difference. It names no Suzatary type, so it can move to Prodrome
//! beside `fold`.

use std::collections::{BTreeMap, BTreeSet};

/// What a reading says of one condition.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict<E> {
    Holds,
    /// With what is wrong.
    Broken(E),
    /// Nothing was learned, so its row stays as it is.
    Unread,
}

/// The ids made of `prefix` and `digits` hex digits. A reading that answers for a family says
/// each of its ids that it does not name holds.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Family {
    pub prefix: String,
    pub digits: usize,
}

impl Family {
    /// The family of the ids [`Family::id`] makes under `prefix`.
    #[must_use]
    pub fn named(prefix: &str) -> Self {
        Self {
            prefix: prefix.to_owned(),
            digits: 12,
        }
    }

    /// The id of `name` in this family: its prefix and the first hex digits of the name's
    /// digest, since a todo id is letters and digits and a name may not be.
    #[must_use]
    pub fn id(&self, name: &str) -> String {
        use sha2::Digest as _;
        let digest = hex::encode(sha2::Sha256::digest(name));
        format!(
            "{}{}",
            self.prefix,
            &digest[..self.digits.min(digest.len())]
        )
    }

    fn has(&self, id: &str) -> bool {
        id.strip_prefix(&self.prefix).is_some_and(|rest| {
            rest.len() == self.digits && rest.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
    }
}

/// A partial reading: an id it neither names nor covers by a family is [`Verdict::Unread`], so
/// the default reading says nothing.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reading<E> {
    /// What was read where a condition holds: the note a row takes when it is completed.
    pub read: String,
    pub said: BTreeMap<String, Verdict<E>>,
    pub cleared: Vec<Family>,
}

impl<E> Default for Reading<E> {
    fn default() -> Self {
        Self {
            read: String::new(),
            said: BTreeMap::new(),
            cleared: Vec::new(),
        }
    }
}

impl<E> Reading<E> {
    /// Whether a family of this reading has `id`.
    #[must_use]
    pub fn covers(&self, id: &str) -> bool {
        self.cleared.iter().any(|family| family.has(id))
    }
}

/// A row a reporter's id already has, holding what it last said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row<H> {
    Open(H),
    Closed(H),
}

/// One write to the row of an id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Write<'r, E> {
    Add(&'r E),
    /// Say this evidence on the row in place of what it holds.
    Say(&'r E),
    /// Broken again, with what is wrong now.
    Reopen(&'r E),
    Complete,
}

/// The writes, in order, after which each broken id of `reading` has an open row that says its
/// evidence, each id that holds has no open row, and every other row is as it was. `says` is
/// whether a row already says an evidence; where it does, applying the writes and asking again
/// gives none.
pub fn writes<'r, E, H>(
    reading: &'r Reading<E>,
    rows: &BTreeMap<String, Row<H>>,
    says: impl Fn(&H, &E) -> bool,
) -> Vec<(String, Write<'r, E>)> {
    let cleared = rows
        .keys()
        .filter(|id| !reading.said.contains_key(*id) && reading.covers(id));
    let ids: BTreeSet<&String> = reading.said.keys().chain(cleared).collect();
    let mut out = Vec::new();
    for id in ids {
        let row = rows.get(id);
        let next: Vec<Write<'r, E>> = match reading.said.get(id).unwrap_or(&Verdict::Holds) {
            Verdict::Broken(evidence) => match row {
                None => vec![Write::Add(evidence)],
                Some(Row::Open(held)) if says(held, evidence) => Vec::new(),
                Some(Row::Open(_)) => vec![Write::Say(evidence)],
                Some(Row::Closed(held)) if says(held, evidence) => vec![Write::Reopen(evidence)],
                Some(Row::Closed(_)) => vec![Write::Reopen(evidence), Write::Say(evidence)],
            },
            Verdict::Holds => match row {
                Some(Row::Open(_)) => vec![Write::Complete],
                Some(Row::Closed(_)) | None => Vec::new(),
            },
            Verdict::Unread => Vec::new(),
        };
        out.extend(next.into_iter().map(|write| (id.clone(), write)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// Two families and two ids outside them, so a reading names, clears and misses rows.
    fn id() -> impl Strategy<Value = String> {
        "(a[0-9a-f]{2}|b[0-1]{2}|a[0-9]{3}|c)"
    }

    fn verdict() -> impl Strategy<Value = Verdict<u8>> {
        prop_oneof![
            Just(Verdict::Holds),
            (0..3u8).prop_map(Verdict::Broken),
            Just(Verdict::Unread),
        ]
    }

    fn reading() -> impl Strategy<Value = Reading<u8>> {
        let family = prop_oneof![Just("a"), Just("b")].prop_map(|prefix| Family {
            prefix: prefix.to_owned(),
            digits: 2,
        });
        (
            prop::collection::btree_map(id(), verdict(), 0..6),
            prop::collection::vec(family, 0..3),
        )
            .prop_map(|(said, cleared)| Reading {
                read: String::new(),
                said,
                cleared,
            })
    }

    fn rows() -> impl Strategy<Value = BTreeMap<String, Row<u8>>> {
        let row = (any::<bool>(), 0..3u8).prop_map(|(open, held)| {
            if open {
                Row::Open(held)
            } else {
                Row::Closed(held)
            }
        });
        prop::collection::btree_map(id(), row, 0..8)
    }

    fn applied(
        mut rows: BTreeMap<String, Row<u8>>,
        writes: &[(String, Write<'_, u8>)],
    ) -> BTreeMap<String, Row<u8>> {
        for (id, write) in writes {
            let next = match (write, rows.get(id)) {
                (Write::Add(e), None) | (Write::Say(e), Some(Row::Open(_))) => Row::Open(**e),
                (Write::Reopen(_), Some(Row::Closed(held))) => Row::Open(*held),
                (Write::Complete, Some(Row::Open(held))) => Row::Closed(*held),
                (write, row) => panic!("{write:?} does not apply to {row:?}"),
            };
            rows.insert(id.clone(), next);
        }
        rows
    }

    proptest! {
        #[test]
        fn a_row_is_open_exactly_while_its_condition_is_broken(
            reading in reading(),
            before in rows(),
        ) {
            let says = |held: &u8, evidence: &u8| held == evidence;
            let after = applied(before.clone(), &writes(&reading, &before, says));
            for id in before.keys().chain(after.keys()).chain(reading.said.keys()) {
                let covered = reading.covers(id);
                match reading.said.get(id) {
                    Some(Verdict::Broken(evidence)) => {
                        prop_assert_eq!(after.get(id), Some(&Row::Open(*evidence)));
                    }
                    Some(Verdict::Holds) => {
                        prop_assert!(!matches!(after.get(id), Some(Row::Open(_))));
                    }
                    None if covered => {
                        prop_assert!(!matches!(after.get(id), Some(Row::Open(_))));
                    }
                    Some(Verdict::Unread) | None => {
                        prop_assert_eq!(after.get(id), before.get(id));
                    }
                }
            }
            prop_assert_eq!(writes(&reading, &after, says), Vec::new());
        }
    }
}
