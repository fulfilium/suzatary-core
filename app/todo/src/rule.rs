//! What a group is made of, in the order its parts count.

use std::cmp::Ordering;

use prodrome_json::FromJson;
use prodrome_todo::group::{Edge, Group};
use schemars::JsonSchema;
use serde::Serialize;

/// What every group's number follows, whatever its parts count for.
pub const PULLS: &str = "The lowest part pulls the hardest.";

/// How much one part counts, beside the others.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, JsonSchema, ts_rs::TS)]
#[serde(tag = "type")]
pub enum Counts {
    /// No other part counts more.
    Most,
    /// Each other part counts more.
    LessThanRest,
    LessThan {
        title: String,
    },
}

impl Counts {
    /// What a page says of the part; a part that counts the most needs no words.
    #[must_use]
    pub fn words(&self) -> Option<String> {
        match self {
            Self::Most => None,
            Self::LessThanRest => Some("counts less than the rest".to_owned()),
            Self::LessThan { title } => Some(format!("counts less than “{title}”")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, JsonSchema, ts_rs::TS)]
pub struct GroupPart {
    pub todo: String,
    pub title: String,
    pub counts: Counts,
}

/// The part that counts more comes first: a lower offset, then a higher weight.
fn by_count(a: &Edge, b: &Edge) -> Ordering {
    a.offset
        .total_cmp(&b.offset)
        .then(b.weight.total_cmp(&a.weight))
}

/// The parts of `group`, the one that counts most first and equal ones in the group's own order.
#[must_use]
pub fn parts(group: &Group, titled: &dyn Fn(&str) -> String) -> Vec<GroupPart> {
    let mut edges: Vec<&Edge> = group.edges().iter().collect();
    edges.sort_by(|a, b| by_count(a, b));
    let [top, ..] = edges.as_slice() else {
        return Vec::new();
    };
    let title = |edge: &Edge| titled(&edge.member.to_string());
    let least = match edges.as_slice() {
        [_, .., before, last] if by_count(before, last).is_lt() => Some(*last),
        _ => None,
    };
    edges
        .iter()
        .map(|edge| GroupPart {
            todo: edge.member.to_string(),
            title: title(edge),
            counts: if by_count(top, edge).is_eq() {
                Counts::Most
            } else if least.is_some_and(|last| by_count(last, edge).is_eq()) {
                Counts::LessThanRest
            } else {
                Counts::LessThan { title: title(top) }
            },
        })
        .collect()
}

/// The same as lines of text: what holds of every group, then each part that counts less.
#[must_use]
pub fn lines(group: &Group, titled: &dyn Fn(&str) -> String) -> Vec<String> {
    let less = parts(group, titled)
        .into_iter()
        .filter_map(|part| Some(format!("{} {}", part.title, part.counts.words()?)));
    std::iter::once(PULLS.to_owned()).chain(less).collect()
}
