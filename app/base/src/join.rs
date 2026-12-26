//! [`Join`]: a value that can be received twice, late and in any order.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

/// What is known once both values are known: associative, commutative and idempotent ([`laws`]).
/// A type made of joinable parts joins part by part, and inherits the laws from them.
pub trait Join {
    #[must_use]
    fn join(self, other: Self) -> Self;
}

impl<T: Ord> Join for BTreeSet<T> {
    fn join(mut self, other: Self) -> Self {
        self.extend(other);
        self
    }
}

/// Key by key; a key only one side holds keeps its value.
impl<K: Ord, V: Join> Join for BTreeMap<K, V> {
    fn join(mut self, other: Self) -> Self {
        for (key, theirs) in other {
            let joined = match self.remove(&key) {
                Some(mine) => mine.join(theirs),
                None => theirs,
            };
            self.insert(key, joined);
        }
        self
    }
}

/// The laws of a [`Join`], for the property test of an instance written by hand.
///
/// # Panics
/// `T`'s join breaks a law on these values.
pub fn laws<T: Join + Clone + PartialEq + Debug>(a: &T, b: &T, c: &T) {
    let join = |a: &T, b: &T| a.clone().join(b.clone());
    assert_eq!(join(a, a), *a, "idempotent");
    assert_eq!(join(a, b), join(b, a), "commutative");
    assert_eq!(join(&join(a, b), c), join(a, &join(b, c)), "associative");
}

#[cfg(test)]
mod tests {
    use proptest::collection::{btree_map, btree_set};
    use proptest::prelude::*;

    use super::*;

    fn sets() -> impl Strategy<Value = BTreeMap<u8, BTreeSet<u8>>> {
        btree_map(0..4u8, btree_set(0..4u8, 0..4), 0..4)
    }

    proptest! {
        #[test]
        fn a_map_of_sets_joins(a in sets(), b in sets(), c in sets()) {
            laws(&a, &b, &c);
        }
    }
}
