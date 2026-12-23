//! What each mounted store's groups say of its top, as the reading its rows of the upkeep chain
//! are kept by (`keep`): broken while the store has groups and no one root. A row's id names its
//! store alone.

use std::collections::BTreeMap;

use prodrome_data::event::TodoId;
use suzatary_todo::one_store::Top;

use crate::secretary::conditions::{Family, Reading, Verdict};
use crate::secretary::keep::Evidence;

const PREFIX: &str = "unranked";
/// The hex digits of a store's digest in its row's id.
const DIGITS: usize = 12;

/// The row's id of the store `name`: a digest, since a todo id is letters and digits.
fn id(name: &str) -> String {
    use sha2::Digest as _;
    let digest = hex::encode(sha2::Sha256::digest(name));
    format!("{PREFIX}{}", &digest[..DIGITS])
}

/// What the store `name` says with `top` at the top of its groups, each goal called by `title`.
/// `None` is a store that did not read.
#[must_use]
pub fn verdict(
    name: &str,
    top: Option<&Top>,
    title: impl Fn(&TodoId) -> String,
) -> (String, Verdict<Evidence>) {
    let verdict = match top {
        None => Verdict::Unread,
        Some(Top::NoGoals | Top::One(_)) => Verdict::Holds,
        Some(Top::Unranked(why)) => Verdict::Broken(Evidence::plain(
            &format!("Give the goals of {name} one top"),
            &why.sentence(title),
            None,
        )),
    };
    (id(name), verdict)
}

/// The mounted stores' verdicts as one reading: a row of a store that is mounted no longer
/// closes.
#[must_use]
pub fn reading(stores: BTreeMap<String, Verdict<Evidence>>) -> Reading<Evidence> {
    Reading {
        read: "The store has one goal at the top, or no goal.".to_owned(),
        cleared: vec![Family {
            prefix: PREFIX.to_owned(),
            digits: DIGITS,
        }],
        said: stores,
    }
}
