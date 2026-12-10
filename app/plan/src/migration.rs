//! The one-time move of a store's `objectives.toml` into the store as todos
//! (`docs/OBJECTIVES-PLAN-2026-12-09.md`, stage 4). This is the one reader of the file.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::Hash;
use prodrome_data::literal::Datetime;
use prodrome_fpl::fpl;
use prodrome_term::term::Term;
use serde::Deserialize;
use suzatary_record::record::{Authored, Entry, MarkupSource, TodoEvent, mk_authored};
use suzatary_todo::authoring::Composed;
use suzatary_todo::shown::open;

use crate::objectives::{ROOT, mean, root};

/// The file as stages 1 to 3 wrote it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Declared {
    genesis: String,
    default: String,
    #[serde(default)]
    objective: Vec<DeclaredObjective>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeclaredObjective {
    name: String,
    /// Stage 1's exponent, which stage 4 replaces: every objective takes −4.
    exponent: f64,
    #[serde(default)]
    todos: Vec<String>,
}

/// The records that hold a file's objectives, and the objectives it declares with no todo, which
/// a mean of references cannot hold and which priced nothing.
#[derive(Debug)]
pub struct Migrated {
    pub records: Vec<TodoEvent>,
    pub empty: Vec<String>,
}

/// The records that hold `text`'s objectives in the store begun by `genesis`, whose todos are
/// `entries` with `records`, written at `at` by `actor`: one for each objective, the mean of its
/// todos sorted by id at [`fpl::PRIORITY_POWER`], then the root [`ROOT`], the geometric mean of
/// the objectives weighted by the file's order, strictest first: of `n` objectives the first
/// weighs `n` and the last 1 ([`root`]). An open todo that no objective names and that is no
/// mean of references goes to the default.
///
/// # Errors
/// Not the file's shape, another store's file, a default that is not declared, an objective
/// whose name is a todo already, or no objective with a todo.
pub fn migrated(
    text: &str,
    genesis: &Hash,
    entries: &[Entry],
    records: &BTreeMap<Hash, &Authored>,
    at: Datetime,
    actor: &str,
) -> Result<Migrated, String> {
    let declared: Declared =
        toml::from_str(text).map_err(|e| format!("objectives.toml: {}", e.message()))?;
    if declared.genesis != genesis.to_hex() {
        return Err(format!(
            "objectives.toml is about the store {}, and this store begins with {}",
            declared.genesis,
            genesis.to_hex()
        ));
    }
    if !declared
        .objective
        .iter()
        .any(|o| o.name == declared.default)
    {
        return Err(format!(
            "objectives.toml: the default {} is not a declared objective",
            declared.default
        ));
    }
    let held: BTreeSet<&str> = entries.iter().map(|entry| entry.key.as_str()).collect();
    let named: BTreeSet<&str> = declared
        .objective
        .iter()
        .flat_map(|o| o.todos.iter().map(String::as_str))
        .collect();
    let unnamed: Vec<&str> = open(entries, records)
        .into_iter()
        .filter(|(entry, record)| {
            !named.contains(entry.key.as_str()) && mean(&record.payload.spec).is_none()
        })
        .map(|(entry, _)| entry.key.as_str())
        .collect();
    let mut migrated = Migrated {
        records: Vec::new(),
        empty: Vec::new(),
    };
    let mut weighted = Vec::new();
    let count = declared.objective.len();
    for (strictness, objective) in declared.objective.iter().enumerate() {
        let mut todos: Vec<String> = objective.todos.clone();
        if objective.name == declared.default {
            todos.extend(unnamed.iter().map(|todo| (*todo).to_owned()));
        }
        if todos.is_empty() {
            migrated.empty.push(objective.name.clone());
            continue;
        }
        todos.sort();
        let spec = Composed {
            own: fpl::mk_absent(),
            children: todos.into_iter().map(|todo| (todo, 1)).collect(),
            p: fpl::PRIORITY_POWER,
        }
        .spec();
        let rationale = format!(
            "Moved from objectives.toml, which gave the exponent {}: the mean of its todos at {}.",
            objective.exponent,
            fpl::PRIORITY_POWER
        );
        migrated
            .records
            .push(record(&held, &objective.name, spec, &rationale, at, actor)?);
        let weight = u32::try_from(count - strictness)
            .map_err(|_| "objectives.toml: more objectives than a weight counts".to_owned())?;
        weighted.push((objective.name.as_str(), weight));
    }
    if weighted.is_empty() {
        return Err("objectives.toml: no objective holds a todo".to_owned());
    }
    let rationale = "Moved from objectives.toml: the geometric mean of the objectives, \
                     weighted by the file's order, strictest first.";
    migrated
        .records
        .push(record(&held, ROOT, root(&weighted), rationale, at, actor)?);
    Ok(migrated)
}

/// A new todo `id` whose function is `spec`.
fn record(
    held: &BTreeSet<&str>,
    id: &str,
    spec: Term,
    rationale: &str,
    at: Datetime,
    actor: &str,
) -> Result<TodoEvent, String> {
    if held.contains(id) {
        return Err(format!(
            "objectives.toml: {id} is already a todo of the store"
        ));
    }
    mk_authored(
        id,
        at,
        actor,
        "todo",
        at,
        MarkupSource::escaped(id),
        spec,
        vec![rationale.to_owned()],
        "",
        "",
        MarkupSource::empty(),
        None,
        vec![],
        vec![],
        "",
    )
    .map_err(|refused| format!("objectives.toml: {refused}"))
}
