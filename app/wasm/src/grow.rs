//! The list's tree, grown here so the pages' module links no term and no trie, and priced
//! through a reading the session keeps.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::TodoId;
use prodrome_term::term::Term;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use suzatary_base::term_json;
use suzatary_base::tree::{
    self, Band, By, Classifier, Member, Members, Monoid, Place, Segment, Tree, Trie,
};
use wasm_bindgen::prelude::*;

use crate::readings::Priced;
use crate::refused;

/// A todo the page places, as it reads its row.
#[derive(Deserialize)]
struct Placed {
    todo: String,
    title: String,
    category: String,
    /// Its own standing: a number or `null` for `∅`, on a loop, or not linked.
    worth: Worth,
    /// Its candidate specs, as the wire prints a term.
    specs: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum Worth {
    Value { v: Option<f64> },
    OnLoop,
    Unlinked,
}

/// A node where it stands, its term and that term's price.
#[derive(Serialize)]
pub(crate) struct Line {
    place: Spot,
    term: Value,
    priced: Priced,
    children: Vec<Line>,
}

#[derive(Serialize)]
#[serde(tag = "type", content = "v")]
enum Spot {
    All,
    Category(String),
    Band(&'static str),
    Todo(String),
}

/// The tree of `members` (JSON, [`Placed`]) grouped by `by` (`category`, `urgency` or `flat`)
/// and then by ancestry, a parent being a member any of whose specs refers to the child, each
/// node's term priced by `price`.
pub(crate) fn grow(
    members: &str,
    by: &str,
    price: &mut impl FnMut(&Term) -> Priced,
) -> Result<Line, JsError> {
    let placed: Vec<Placed> =
        serde_json::from_str(members).map_err(|e| refused(format!("members: {e}")))?;
    let ids: BTreeSet<&str> = placed.iter().map(|p| p.todo.as_str()).collect();
    let mut parents: BTreeMap<String, BTreeSet<TodoId>> = BTreeMap::new();
    for p in &placed {
        let Ok(parent) = TodoId::new(p.todo.clone()) else {
            continue;
        };
        for spec in p.specs.iter().filter_map(|s| term_json::from_json(s).ok()) {
            for child in tree::refs(&spec).into_iter().filter(|c| ids.contains(c)) {
                parents
                    .entry(child.to_owned())
                    .or_default()
                    .insert(parent.clone());
            }
        }
    }
    let members: Members = placed
        .into_iter()
        .filter_map(|p| {
            let band = match p.worth {
                Worth::Value { v } => Band::of(v),
                Worth::OnLoop | Worth::Unlinked => Band::Problem,
            };
            let member = Member {
                title: p.title,
                category: p.category,
                band,
                parents: parents.remove(&p.todo).unwrap_or_default(),
            };
            Some((TodoId::new(p.todo).ok()?, member))
        })
        .collect();
    let classifier = match by {
        "category" => Classifier::by(By::Category),
        "urgency" => Classifier::by(By::Urgency),
        "flat" => Classifier::empty(),
        other => return Err(refused(format!("no grouping {other}"))),
    }
    .combine(Classifier::by(By::Ancestry));
    let grown = Trie::of(&members, &classifier).tree().scan(&mut tree::term);
    Ok(line(grown, price))
}

fn line(t: Tree<(Place, Term)>, price: &mut impl FnMut(&Term) -> Priced) -> Line {
    let (place, term) = t.node;
    Line {
        place: match place {
            Place::All => Spot::All,
            Place::At(Segment::Category(c)) => Spot::Category(c),
            Place::At(Segment::Band(b)) => Spot::Band(b.label()),
            Place::At(Segment::Todo(id)) => Spot::Todo(id.as_str().to_owned()),
        },
        priced: price(&term),
        term: term_json::to_json(&term),
        children: t.children.into_iter().map(|c| line(c, price)).collect(),
    }
}
