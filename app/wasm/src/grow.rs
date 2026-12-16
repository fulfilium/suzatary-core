//! The list's tree, grown here so the pages' module links no term and no trie, and priced
//! through a reading the session keeps.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::TodoId;
use prodrome_term::term::Term;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use suzatary_base::term_json;
use suzatary_base::tree::{
    self, Above, Band, By, Classifier, Kind, Member, Members, Monoid, Place, Segment, Tree,
};
use suzatary_record::group::{self, Group};
use suzatary_record::role::Role;
use wasm_bindgen::prelude::*;

use crate::readings::Priced;
use crate::{parsed, refused};

/// A todo the page places, as it reads its row.
#[derive(Deserialize)]
struct Placed {
    todo: String,
    title: String,
    /// The constructor that draws it: with its term, what it is.
    kind: String,
    /// Its own standing: a number or `null` for `∅`, on a loop, or not linked.
    worth: Worth,
    /// Its candidate specs, as the wire prints a term.
    specs: Vec<Value>,
    /// The situations it moves.
    moves: Vec<String>,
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
    /// The rule of a todo whose one spec is a group, in `Group::rule`'s words; empty otherwise.
    rule: Vec<String>,
    children: Vec<Line>,
}

#[derive(Serialize)]
#[serde(tag = "type", content = "v")]
enum Spot {
    All,
    Sections,
    Band(&'static str),
    Todo(String),
    /// A situation: it has a level, and no price reads it.
    Situation(String),
    Root(String),
    Unattached,
}

/// The tree of `members` (JSON, [`Placed`]) grouped by `by` (`groups`, `urgency` or `flat`)
/// and then by ancestry, a parent being a member any of whose specs refers to the child, each
/// node's term priced by `price`.
pub(crate) fn grow(
    members: &str,
    by: &str,
    price: &mut impl FnMut(&Term) -> Priced,
) -> Result<Line, JsError> {
    let placed: Vec<Placed> = parsed("members", members)?;
    let specs: Vec<Vec<Term>> = placed
        .iter()
        .map(|p| {
            p.specs
                .iter()
                .filter_map(|s| term_json::from_json(s).ok())
                .collect()
        })
        .collect();
    let situations: BTreeSet<String> = placed
        .iter()
        .zip(&specs)
        .filter(|(p, specs)| {
            specs
                .first()
                .is_some_and(|spec| Role::of(&p.kind, spec) == Role::Situation)
        })
        .map(|(p, _)| p.todo.clone())
        .collect();
    let grouped: Vec<(&str, Group)> = placed
        .iter()
        .zip(&specs)
        .filter_map(|(p, specs)| match specs.as_slice() {
            [spec] => Some((p.todo.as_str(), Group::of(spec)?)),
            _ => None,
        })
        .collect();
    let by_id: BTreeMap<&str, &str> = placed
        .iter()
        .map(|p| (p.todo.as_str(), p.title.as_str()))
        .collect();
    let titled = |id: &str| {
        by_id
            .get(id)
            .map_or_else(|| id.to_owned(), |t| (*t).to_owned())
    };
    let rules: BTreeMap<String, Vec<String>> = grouped
        .iter()
        .map(|(todo, group)| ((*todo).to_owned(), group.rule(&titled)))
        .collect();
    let sections = group::sections_of(&group::of_one_store(placed.iter().zip(&specs).filter_map(
        |(p, specs)| match specs.as_slice() {
            [spec] => Some((TodoId::new(p.todo.clone()).ok()?, spec)),
            _ => None,
        },
    )));
    let named: Vec<(TodoId, &Vec<Term>, Vec<TodoId>)> = placed
        .iter()
        .zip(&specs)
        .filter_map(|(p, specs)| {
            let moves = p.moves.iter().filter_map(|m| TodoId::new(m.clone()).ok());
            Some((TodoId::new(p.todo.clone()).ok()?, specs, moves.collect()))
        })
        .collect();
    let mut parents = tree::parents(named.iter().map(|(todo, specs, moves)| Above {
        todo,
        specs: specs.iter().collect(),
        moves: moves.iter().collect(),
    }));
    let members: Members = placed
        .into_iter()
        .filter_map(|p| {
            let band = match p.worth {
                Worth::Value { v } => Band::of(v),
                Worth::OnLoop | Worth::Unlinked => Band::Problem,
            };
            let todo = TodoId::new(p.todo.clone()).ok()?;
            let member = Member {
                title: p.title,
                band,
                kind: if situations.contains(&p.todo) {
                    Kind::Situation
                } else {
                    Kind::Todo
                },
                parents: parents.remove(&todo).unwrap_or_default(),
            };
            Some((todo, member))
        })
        .collect();
    let (members, classifier) = match by {
        "groups" => (members, Classifier::by(By::Attachment(sections))),
        "urgency" => (members, Classifier::by(By::Urgency)),
        "flat" => (
            tree::without(members, &not_actions(&rules, &situations)),
            Classifier::empty(),
        ),
        other => return Err(refused(format!("no grouping {other}"))),
    };
    let classifier = classifier.combine(Classifier::by(By::Ancestry));
    let grown = classifier.grow(&members).scan(&mut tree::term);
    Ok(line(grown, &rules, price))
}

/// The todos that have a rule, the groups, and the situations: what a flat list leaves out.
fn not_actions(
    rules: &BTreeMap<String, Vec<String>>,
    situations: &BTreeSet<String>,
) -> BTreeSet<TodoId> {
    rules
        .keys()
        .chain(situations)
        .filter_map(|todo| TodoId::new(todo.clone()).ok())
        .collect()
}

fn line(
    t: Tree<(Place, Term)>,
    rules: &BTreeMap<String, Vec<String>>,
    price: &mut impl FnMut(&Term) -> Priced,
) -> Line {
    let (place, term) = t.node;
    let place = match place {
        Place::All => Spot::All,
        Place::Sections => Spot::Sections,
        Place::Root(id) => Spot::Root(id.as_str().to_owned()),
        Place::At(Segment::Unattached) => Spot::Unattached,
        Place::At(Segment::Band(b)) => Spot::Band(b.label()),
        Place::At(Segment::Situation(id)) => Spot::Situation(id.as_str().to_owned()),
        Place::At(Segment::Todo(id)) => Spot::Todo(id.as_str().to_owned()),
    };
    let rule = match &place {
        Spot::Todo(id) => rules.get(id).cloned().unwrap_or_default(),
        Spot::All
        | Spot::Sections
        | Spot::Root(_)
        | Spot::Unattached
        | Spot::Band(_)
        | Spot::Situation(_) => Vec::new(),
    };
    Line {
        place,
        priced: price(&term),
        term: term_json::to_json(&term),
        rule,
        children: t
            .children
            .into_iter()
            .map(|c| line(c, rules, price))
            .collect(),
    }
}
