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
    /// No other part is sure to count more.
    Most,
    /// Each other part counts more.
    LessThanRest,
    LessThan {
        title: String,
    },
}

impl Counts {
    /// What a page says of the part; one that no other outcounts needs no words.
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

/// `a` counts more than `b` whatever the parts' own numbers are: a part that leads by its offset
/// and trails by its weight can count more or less, by those numbers.
fn outcounts(a: &Edge, b: &Edge) -> bool {
    by_count(a, b).is_lt() && a.weight >= b.weight
}

/// The parts of `group`, the one that counts most first and equal ones in the group's own order.
#[must_use]
pub fn parts(group: &Group, titled: &dyn Fn(&str) -> String) -> Vec<GroupPart> {
    let mut edges: Vec<&Edge> = group.edges().iter().collect();
    edges.sort_by(|a, b| by_count(a, b));
    let title = |edge: &Edge| titled(&edge.member.to_string());
    let counts = |edge: &Edge| {
        let more: Vec<&Edge> = edges
            .iter()
            .copied()
            .filter(|other| outcounts(other, edge))
            .collect();
        match more.as_slice() {
            [] => Counts::Most,
            [_, _, ..] if more.len() + 1 == edges.len() => Counts::LessThanRest,
            [first, ..] => Counts::LessThan {
                title: title(first),
            },
        }
    };
    edges
        .iter()
        .map(|edge| GroupPart {
            todo: edge.member.to_string(),
            title: title(edge),
            counts: counts(edge),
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
