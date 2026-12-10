//! The one-time move of a store's `objectives.toml` into the store as todos
//! (`docs/OBJECTIVES-PLAN-2026-12-09.md`, stage 4). This is the one reader of the file.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::Hash;
use prodrome_data::literal::Datetime;
use prodrome_fpl::fpl;
use serde::Deserialize;
use suzatary_record::record::{Authored, Entry, MarkupSource, TodoEvent, mk_authored};
use suzatary_todo::authoring::Composed;
use suzatary_todo::shown::open;

use crate::objectives::{ROOT, mean};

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

/// Why a file does not move into its store.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unmigrated {
    #[error("objectives.toml: {0}")]
    Unread(String),
    #[error("objectives.toml is about the store {declared}, and this store begins with {store}")]
    OtherStore { declared: String, store: String },
    #[error("objectives.toml: the default {0} is not a declared objective")]
    NoDefault(String),
    #[error("objectives.toml: {0} is already a todo of the store")]
    Taken(String),
    #[error("objectives.toml: no objective holds a todo")]
    Empty,
    #[error("objectives.toml: {0}")]
    Refused(String),
}

/// The records that hold `text`'s objectives in the store begun by `genesis`, whose todos are
/// `entries` with `records`, written at `at` by `actor`: one for each objective, the mean of its
/// todos sorted by id with the file's exponent, then the root [`ROOT`], the geometric mean of the
/// objectives in the file's order. An open todo that no objective names and that is no mean of
/// references goes to the default. Under these records each open todo has the price the file
/// gave it, except a mean of references, which is read through to its members.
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
) -> Result<Migrated, Unmigrated> {
    let declared: Declared =
        toml::from_str(text).map_err(|e| Unmigrated::Unread(e.message().to_owned()))?;
    if declared.genesis != genesis.to_hex() {
        return Err(Unmigrated::OtherStore {
            declared: declared.genesis,
            store: genesis.to_hex(),
        });
    }
    if !declared
        .objective
        .iter()
        .any(|o| o.name == declared.default)
    {
        return Err(Unmigrated::NoDefault(declared.default));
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
    let mut objectives = Vec::new();
    for objective in &declared.objective {
        let mut todos: Vec<String> = objective.todos.clone();
        if objective.name == declared.default {
            todos.extend(unnamed.iter().map(|todo| (*todo).to_owned()));
        }
        if todos.is_empty() {
            migrated.empty.push(objective.name.clone());
            continue;
        }
        todos.sort();
        let rationale = format!(
            "Moved from objectives.toml: the mean of its todos at exponent {}.",
            objective.exponent
        );
        migrated.records.push(record(
            &held,
            &objective.name,
            todos,
            objective.exponent,
            &rationale,
            at,
            actor,
        )?);
        objectives.push(objective.name.clone());
    }
    if objectives.is_empty() {
        return Err(Unmigrated::Empty);
    }
    let rationale = "Moved from objectives.toml: the geometric mean of the objectives.";
    migrated
        .records
        .push(record(&held, ROOT, objectives, 0.0, rationale, at, actor)?);
    Ok(migrated)
}

/// A new todo `id` whose function is the mean of `members` with exponent `p`.
fn record(
    held: &BTreeSet<&str>,
    id: &str,
    members: Vec<String>,
    p: f64,
    rationale: &str,
    at: Datetime,
    actor: &str,
) -> Result<TodoEvent, Unmigrated> {
    if held.contains(id) {
        return Err(Unmigrated::Taken(id.to_owned()));
    }
    let spec = Composed {
        own: fpl::mk_absent(),
        children: members,
        p,
    }
    .spec();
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
    .map_err(|refused| Unmigrated::Refused(refused.to_string()))
}
