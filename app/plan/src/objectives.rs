//! A store's objectives, read from the store (`docs/OBJECTIVES-PLAN-2026-12-09.md`). An objective
//! is an open todo whose term is a mean of references to todos of its own store and nothing
//! else, and the root is the objective [`ROOT`] ([`root`]). The plan tree is the root's term with each
//! reference to an objective replaced by that objective's tree. The kernel's `plan` module
//! values the tree and prices each leaf; this module builds only its inputs.

use std::collections::BTreeMap;

use prodrome_data::event::TodoId;
use prodrome_data::instant::Instant;
use prodrome_fpl::fpl::{self, Env};
use prodrome_fpl::plan::{self, Answer, Course, PLAN_EXPONENT, Plan, Todo, Todos};
use prodrome_term::term::{Expanded, ExpandedF, KernelF, Term};
use suzatary_record::group::Group;
use suzatary_record::record::{Authored, Entry};
use suzatary_todo::authoring::{Composed, deadline};

/// The id of the todo whose function is the store's plan. A store with no open objective of
/// this id declares no objectives.
pub const ROOT: &str = "plan";

/// The root's term over `weighted` objectives: their geometric mean, each objective weighted by
/// as many references to it as its weight, since a `Conj` has no weights. Strictness between
/// objectives lives here; each objective takes the mean of its members at
/// [`fpl::PRIORITY_POWER`], as a parent does.
#[must_use]
pub fn root(weighted: &[(&str, usize)]) -> Term {
    Composed {
        own: fpl::mk_absent(),
        children: weighted
            .iter()
            .flat_map(|&(objective, weight)| std::iter::repeat_n(objective.to_owned(), weight))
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

/// A mean of references: the todos `term` takes the mean of, each repeated by its weight, and
/// its exponent, where `term` is a group ([`Group`]) with no offset on any member.
#[must_use]
pub fn mean(term: &Term) -> Option<(Vec<&str>, f64)> {
    let group = Group::of(term)?;
    group
        .members
        .iter()
        .all(|member| member.offset.is_none())
        .then(|| {
            let members = group
                .members
                .iter()
                .flat_map(|member| std::iter::repeat_n(member.id, member.weight))
                .collect();
            (members, group.exponent)
        })
}

struct Objective<'a> {
    id: &'a TodoId,
    members: Vec<&'a str>,
    p: f64,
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
        let objectives: BTreeMap<&str, Objective<'_>> = open
            .iter()
            .filter_map(|(entry, record)| {
                let (members, p) = mean(&record.payload.spec)?;
                Some((
                    entry.key.as_str(),
                    Objective {
                        id: &entry.key,
                        members,
                        p,
                    },
                ))
            })
            .collect();
        let root = objectives.get(ROOT)?;
        let mut labels = BTreeMap::new();
        let tree = Tree {
            objectives: &objectives,
            path: Vec::new(),
            labels: &mut labels,
        }
        .of(root);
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
    labels: &'w mut BTreeMap<&'a str, &'a TodoId>,
}

impl<'a> Tree<'_, 'a> {
    fn of(&mut self, objective: &Objective<'a>) -> Expanded {
        self.path.push(objective.id.as_str());
        let objectives = self.objectives;
        let terms = objective
            .members
            .iter()
            .map(|&member| match objectives.get(member) {
                Some(inner) if !self.path.contains(&member) => self.of(inner),
                Some(_) | None => {
                    self.labels.entry(member).or_insert(objective.id);
                    reference(member)
                }
            })
            .collect();
        self.path.pop();
        Expanded::new(ExpandedF::Kernel(KernelF::Conj {
            terms,
            p: objective.p,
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
