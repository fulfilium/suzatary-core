//! A store's objectives: the declaration `objectives.toml` holds beside the store, the plan tree
//! it makes of the store's open todos, and the price of each open todo under that tree
//! (`docs/OBJECTIVES-PLAN-2026-12-09.md`). The kernel's `plan` module computes the value and the
//! price; this module builds only its inputs.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::{Hash, TodoId};
use prodrome_data::instant::Instant;
use prodrome_fpl::fpl::{self, Env, mk_conj};
use prodrome_fpl::plan::{self, Course, PLAN_EXPONENT, Plan, Todo, Todos};
use prodrome_term::term::{Expanded, ExpandedF, KernelF};
use serde::Deserialize;
use suzatary_record::record::Entry;

/// The file beside a store that declares its objectives.
pub const FILE: &str = "objectives.toml";

/// The exponent of the mean over the objectives at the root: the geometric mean.
const ROOT: f64 = 0.0;

/// The objectives of one store, in the order the declaration gives them.
///
/// Only [`Objectives::parse`] makes one, so the objectives are not empty, their names are
/// distinct, each todo is attached to at most one, and the default is one of them.
#[derive(Debug, Clone, PartialEq)]
pub struct Objectives {
    genesis: Hash,
    declared: Vec<Objective>,
    /// The index of the objective a todo that no objective names is under.
    default: usize,
    attached: BTreeMap<TodoId, usize>,
}

/// One objective: its name and the exponent of the mean over its open todos.
#[derive(Debug, Clone, PartialEq)]
pub struct Objective {
    pub name: String,
    pub exponent: Exponent,
}

/// An exponent that the kernel's `Conj` admits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Exponent(f64);

impl Exponent {
    /// `p`, where a `Conj` with exponent `p` is a term.
    ///
    /// # Errors
    /// The kernel's refusal of `p`.
    pub fn new(p: f64) -> Result<Exponent, String> {
        mk_conj(Vec::new(), p)
            .map(|_| Exponent(p))
            .map_err(|refused| refused.0)
    }

    #[must_use]
    pub fn get(self) -> f64 {
        self.0
    }
}

/// Why a declaration is not a store's objectives.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ObjectivesError {
    #[error("objectives.toml: {0}")]
    Unread(String),
    #[error("objectives.toml: genesis {0:?} is not an object's name")]
    NotAGenesis(String),
    #[error("objectives.toml: declares no objective")]
    Empty,
    #[error("objectives.toml: the objective {0} is declared twice")]
    Twice(String),
    #[error("objectives.toml: {0:?} is not a todo id")]
    NotATodo(String),
    #[error("objectives.toml: {todo} is attached to {first} and to {second}")]
    AttachedTwice {
        todo: String,
        first: String,
        second: String,
    },
    #[error("objectives.toml: the default {0} is not a declared objective")]
    NoDefault(String),
    #[error("objectives.toml: the exponent of {objective}: {why}")]
    Exponent { objective: String, why: String },
}

/// The file as written, before [`Objectives::parse`] reads it.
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

impl Objectives {
    /// The objectives `text` declares, in `objectives.toml`'s shape.
    ///
    /// # Errors
    /// Not that shape, or a declaration that breaks an invariant of [`Objectives`].
    pub fn parse(text: &str) -> Result<Objectives, ObjectivesError> {
        let declared: Declared =
            toml::from_str(text).map_err(|e| ObjectivesError::Unread(e.message().to_owned()))?;
        let genesis = Hash::new(declared.genesis.clone())
            .map_err(|_| ObjectivesError::NotAGenesis(declared.genesis))?;
        if declared.objective.is_empty() {
            return Err(ObjectivesError::Empty);
        }
        let mut names = BTreeSet::new();
        let mut objectives = Vec::with_capacity(declared.objective.len());
        let mut attached: BTreeMap<TodoId, usize> = BTreeMap::new();
        for (index, objective) in declared.objective.into_iter().enumerate() {
            if !names.insert(objective.name.clone()) {
                return Err(ObjectivesError::Twice(objective.name));
            }
            let exponent =
                Exponent::new(objective.exponent).map_err(|why| ObjectivesError::Exponent {
                    objective: objective.name.clone(),
                    why,
                })?;
            for todo in objective.todos {
                let id = TodoId::new(todo.clone()).map_err(|_| ObjectivesError::NotATodo(todo))?;
                if let Some(first) = attached.insert(id.clone(), index) {
                    return Err(ObjectivesError::AttachedTwice {
                        todo: id.as_str().to_owned(),
                        first: objectives
                            .get(first)
                            .map_or(&objective.name, |o: &Objective| &o.name)
                            .clone(),
                        second: objective.name.clone(),
                    });
                }
            }
            objectives.push(Objective {
                name: objective.name,
                exponent,
            });
        }
        let default = objectives
            .iter()
            .position(|objective| objective.name == declared.default)
            .ok_or(ObjectivesError::NoDefault(declared.default))?;
        Ok(Objectives {
            genesis,
            declared: objectives,
            default,
            attached,
        })
    }

    /// The genesis of the store whose todos these objectives hold.
    #[must_use]
    pub fn genesis(&self) -> &Hash {
        &self.genesis
    }

    /// The objective `todo` is under: the one that names it, else the default.
    #[must_use]
    pub fn of(&self, todo: &TodoId) -> &Objective {
        &self.declared[self.index(todo)]
    }

    fn index(&self, todo: &TodoId) -> usize {
        self.attached.get(todo).copied().unwrap_or(self.default)
    }

    /// Each objective with the todos of `open` under it, in the declared order; an objective
    /// with none is left out, since a `Conj` of no member reads 0.5 and not `∅`.
    #[must_use]
    pub fn members<'t>(
        &self,
        open: impl IntoIterator<Item = &'t TodoId>,
    ) -> Vec<(&Objective, Vec<&'t TodoId>)> {
        let mut members: Vec<Vec<&TodoId>> = vec![Vec::new(); self.declared.len()];
        for todo in open {
            members[self.index(todo)].push(todo);
        }
        self.declared
            .iter()
            .zip(members)
            .filter(|(_, todos)| !todos.is_empty())
            .collect()
    }

    /// The tree of `open`: the geometric mean of the objectives, each the mean of its todos with
    /// its own exponent, each todo a reference to itself in this store. `None` where `open` is
    /// empty.
    #[must_use]
    pub fn tree<'t>(&self, open: impl IntoIterator<Item = &'t TodoId>) -> Option<Expanded> {
        let objectives: Vec<Expanded> = self
            .members(open)
            .into_iter()
            .map(|(objective, todos)| {
                let references = todos.into_iter().map(reference).collect();
                conj(references, objective.exponent.0)
            })
            .collect();
        (!objectives.is_empty()).then(|| conj(objectives, ROOT))
    }

    /// The price of each of `open` under the plan in which no todo is done: the kernel's
    /// [`plan::Objective::price`] over [`Objectives::tree`], each todo's course read against
    /// `env` at `now`. A todo whose fulfillment now is no number is in no objective and has no
    /// price.
    #[must_use]
    pub fn prices<'e>(
        &self,
        open: impl IntoIterator<Item = &'e Entry>,
        env: &Env,
        now: Instant,
    ) -> BTreeMap<TodoId, f64> {
        let courses: BTreeMap<TodoId, Course> = open
            .into_iter()
            .filter_map(|entry| course(entry, now))
            .collect();
        let Some(tree) = self.tree(courses.keys()) else {
            return BTreeMap::new();
        };
        let ids: Vec<TodoId> = courses.keys().cloned().collect();
        let todos: Todos = courses
            .into_iter()
            .map(|(id, course)| (key(&id), Todo::Live(course)))
            .collect();
        let valued = plan::Objective {
            tree: &tree,
            todos: &todos,
            env,
            now,
            exponent: PLAN_EXPONENT,
        };
        let nothing_done = Plan::new();
        ids.into_iter()
            .map(|id| {
                let price = valued.price(&nothing_done, &key(&id));
                (id, price)
            })
            .collect()
    }
}

/// The course of `entry` as the kernel's plan reads it: its function in force now, where its
/// fulfillment now is a number.
fn course(entry: &Entry, now: Instant) -> Option<(TodoId, Course)> {
    entry.value().ok().flatten()?;
    match entry.linked().at(now) {
        fpl::Standing::Term(closed) => Some((entry.key.clone(), Course::Open(closed.clone()))),
        fpl::Standing::OnLoop | fpl::Standing::Unknown(_) => None,
    }
}

fn key(todo: &TodoId) -> plan::Key {
    (None, todo.as_str().to_owned())
}

fn reference(todo: &TodoId) -> Expanded {
    Expanded::new(ExpandedF::Ref {
        store: None,
        entity: todo.as_str().to_owned(),
    })
}

fn conj(terms: Vec<Expanded>, p: f64) -> Expanded {
    Expanded::new(ExpandedF::Kernel(KernelF::Conj { terms, p }))
}
