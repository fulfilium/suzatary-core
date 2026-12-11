//! A store's objectives, read from the store (`docs/OBJECTIVES-PLAN-2026-12-09.md`). An objective
//! is an open todo whose term is a mean of references to todos of its own store and nothing
//! else, and the root is the objective [`ROOT`] ([`root`]). The plan tree is the root's term with each
//! reference to an objective replaced by that objective's tree. The kernel's `plan` module
//! values the tree and prices each leaf; this module builds only its inputs.
//!
//! The Prodrome's `groups::Plan` does the same for a store of `Mean` groups. This module stays
//! because it also reads the `Conj` that every stored objective still is, finds the root by its
//! id, and keeps a missed todo in its objective with its reading at the deadline.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::TodoId;
use prodrome_data::instant::Instant;
use prodrome_fpl::fpl::{self, Env};
use prodrome_fpl::plan::{self, Answer, Course, PLAN_EXPONENT, Plan, Todo, Todos};
use prodrome_term::term::{Expanded, ExpandedF, KernelF, Member, Term};
use suzatary_record::group::Group;
use suzatary_record::record::{Authored, Entry};
use suzatary_todo::authoring::{Composed, deadline};

/// The id of the todo whose function is the store's plan. A store with no open objective of
/// this id declares no objectives.
pub const ROOT: &str = "plan";

/// The root's term over `weighted` objectives: their geometric mean, each objective with its
/// weight. Strictness between objectives lives here; each objective takes the mean of its
/// members at [`fpl::PRIORITY_POWER`], as a parent does.
#[must_use]
pub fn root(weighted: &[(&str, u32)]) -> Term {
    Composed {
        own: fpl::mk_absent(),
        children: weighted
            .iter()
            .map(|&(objective, weight)| (objective.to_owned(), weight))
            .collect(),
        p: 0.0,
    }
    .spec()
}

/// An open todo under its store's objectives: what it costs, and the objective whose term names
/// it first, depth first from the root.
#[derive(Debug, Clone, PartialEq)]
pub struct Priced {
    pub price: Price,
    pub objective: TodoId,
}

/// A leaf's price. A todo whose deadline has passed is missed: no plan can do it, so it has no
/// price, and it keeps its reading at the deadline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Price {
    /// Low is urgent.
    Open(f64),
    Missed(Option<f64>),
}

/// A mean of references: `term` as a [`Group`], where no member has an offset.
#[must_use]
pub fn mean(term: &Term) -> Option<Group<'_>> {
    Group::of(term).filter(|group| group.members.iter().all(|member| member.offset.is_none()))
}

struct Objective<'a> {
    id: &'a TodoId,
    group: Group<'a>,
}

/// A store's plan as the kernel values it: the tree, each leaf's course, and for each leaf the
/// objective that names it first and the answer of its course now.
pub struct Planned {
    pub tree: Expanded,
    pub todos: Todos,
    pub leaves: BTreeMap<TodoId, (TodoId, Answer)>,
}

impl Planned {
    /// The plan of the store whose open todos are `open`, with their records, each course read
    /// at `now` against `env`; `None` where the store has no root. The leaves are the todos that
    /// the tree reaches and whose fulfillment now is a number; an objective is no leaf.
    #[must_use]
    pub fn of(open: &[(&Entry, &Authored)], env: &Env, now: Instant) -> Option<Planned> {
        let Grown { tree, labels, .. } = Grown::of(open)?;
        let mut todos = Todos::new();
        let mut leaves = BTreeMap::new();
        for (entry, record) in open {
            let (Some(objective), Some(course)) =
                (labels.get(entry.key.as_str()), course(entry, record, now))
            else {
                continue;
            };
            let answer = course.answer(now, env);
            todos.insert(key(entry.key.as_str()), Todo::Live(course));
            leaves.insert(entry.key.clone(), ((*objective).clone(), answer));
        }
        Some(Planned {
            tree,
            todos,
            leaves,
        })
    }

    /// The kernel's valuation of this plan against `env` at `now`.
    #[must_use]
    pub fn valued<'a>(&'a self, env: &'a Env, now: Instant) -> plan::Objective<'a> {
        plan::Objective {
            tree: &self.tree,
            todos: &self.todos,
            env,
            now,
            exponent: PLAN_EXPONENT,
        }
    }
}

/// The tree of a store that has a root, and what it reaches: the objectives it inlines, and for
/// each todo at a leaf the objective that names it first.
pub struct Grown<'a> {
    pub tree: Expanded,
    pub objectives: BTreeSet<&'a str>,
    pub labels: BTreeMap<&'a str, &'a TodoId>,
}

impl<'a> Grown<'a> {
    /// The tree of the store whose open todos are `open`; `None` where the store has no root.
    #[must_use]
    pub fn of(open: &[(&'a Entry, &'a Authored)]) -> Option<Grown<'a>> {
        let objectives: BTreeMap<&str, Objective<'_>> = open
            .iter()
            .filter_map(|(entry, record)| {
                let group = mean(&record.payload.spec)?;
                Some((
                    entry.key.as_str(),
                    Objective {
                        id: &entry.key,
                        group,
                    },
                ))
            })
            .collect();
        let root = objectives.get(ROOT)?;
        let mut reached = Reached::default();
        let tree = Tree {
            objectives: &objectives,
            path: Vec::new(),
            reached: &mut reached,
        }
        .of(root);
        Some(Grown {
            tree,
            objectives: reached.objectives,
            labels: reached.labels,
        })
    }
}

/// The price of each leaf of the store's plan ([`Planned::of`]) under `plan`: the kernel's
/// [`plan::Objective::price`], or [`Price::Missed`] where the leaf's deadline has passed. Empty
/// where the store has no root.
#[must_use]
pub fn prices(
    open: &[(&Entry, &Authored)],
    env: &Env,
    now: Instant,
    plan: &Plan,
) -> BTreeMap<TodoId, Priced> {
    let Some(planned) = Planned::of(open, env, now) else {
        return BTreeMap::new();
    };
    let valued = planned.valued(env, now);
    planned
        .leaves
        .iter()
        .map(|(leaf, (objective, answer))| {
            let price = match answer {
                Answer::Ongoing(_) => Price::Open(valued.price(plan, &key(leaf.as_str()))),
                Answer::Missed(reading) => Price::Missed(*reading),
            };
            (
                leaf.clone(),
                Priced {
                    price,
                    objective: objective.clone(),
                },
            )
        })
        .collect()
}

/// The walk that inlines objectives. `path` holds the objectives above the one being read, so a
/// loop that two replicas wrote ends in a reference, which reads `∅`.
struct Tree<'w, 'a> {
    objectives: &'w BTreeMap<&'a str, Objective<'a>>,
    path: Vec<&'a str>,
    reached: &'w mut Reached<'a>,
}

#[derive(Default)]
struct Reached<'a> {
    objectives: BTreeSet<&'a str>,
    labels: BTreeMap<&'a str, &'a TodoId>,
}

impl<'a> Tree<'_, 'a> {
    fn of(&mut self, objective: &Objective<'a>) -> Expanded {
        self.path.push(objective.id.as_str());
        self.reached.objectives.insert(objective.id.as_str());
        let objectives = self.objectives;
        let members = objective
            .group
            .members
            .iter()
            .map(|member| Member {
                weight: member.weight,
                term: match objectives.get(member.id) {
                    Some(inner) if !self.path.contains(&member.id) => self.of(inner),
                    Some(_) | None => {
                        self.reached.labels.entry(member.id).or_insert(objective.id);
                        reference(member.id)
                    }
                },
            })
            .collect();
        self.path.pop();
        Expanded::new(ExpandedF::Kernel(KernelF::Mean {
            members,
            p: objective.group.exponent,
        }))
    }
}

/// The course of `entry` as the kernel's plan reads it: its function in force now, where its
/// fulfillment now is a number, missable at the deadline its record states.
fn course(entry: &Entry, record: &Authored, now: Instant) -> Option<Course> {
    entry.value().ok().flatten()?;
    match entry.linked().at(now) {
        fpl::Standing::Term(closed) => Some(match deadline(&record.payload.spec) {
            Some(deadline) => Course::Missable {
                term: closed.clone(),
                deadline,
            },
            None => Course::Open(closed.clone()),
        }),
        fpl::Standing::OnLoop | fpl::Standing::Unknown(_) => None,
    }
}

/// The kernel's name of `todo` of the store the plan is about.
#[must_use]
pub fn key(todo: &str) -> plan::Key {
    (None, todo.to_owned())
}

fn reference(todo: &str) -> Expanded {
    Expanded::new(ExpandedF::Ref {
        store: None,
        entity: todo.to_owned(),
    })
}
