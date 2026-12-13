//! A store's objectives, read from the store (`docs/OBJECTIVES-PLAN-2026-12-09.md`). An objective
//! is an open todo whose term is a mean of references to todos of its own store and nothing
//! else, and the root is the one objective that no objective names, as the Prodrome's
//! `groups::Plan` finds it. The plan tree is the root's term with each reference to an objective
//! replaced by that objective's tree. The kernel's `plan` module values the tree and prices each
//! leaf; this module builds only its inputs.
//! The Prodrome's `groups::Plan` reads `Mean` groups alone; this module also reads the `Conj`. A
//! situation is no leaf and no objective, so no price reads its level.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::TodoId;
use prodrome_data::instant::Instant;
use prodrome_fpl::fpl::{self, Env};
use prodrome_fpl::plan::{
    self, Actions, Against, Answer, Course, Leaf, PLAN_EXPONENT, Plan, Situations,
};
use prodrome_term::term::{Expanded, ExpandedF, KernelF, Member, Term};
use suzatary_record::group::{self, Group};
use suzatary_record::record::{Authored, Entry};
use suzatary_record::role::Role;
use suzatary_record::todo::Stated;
use suzatary_todo::authoring::Composed;

/// The root's term over `weighted` objectives: their geometric mean, each with its weight. Each
/// objective takes the mean of its members at [`fpl::PRIORITY_POWER`], as a parent does.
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

/// An open todo under its store's objectives: what it costs, and every objective of the tree
/// whose term names it, in id order.
#[derive(Debug, Clone, PartialEq)]
pub struct Priced {
    pub price: Price,
    pub groups: BTreeSet<TodoId>,
}

/// A leaf's price. A one-shot todo whose deadline has passed is missed: no plan can do it, so it
/// has no price, and it keeps its reading at the deadline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Price {
    /// Low is urgent.
    Open(f64),
    Missed(Option<f64>),
}

struct Objective<'a> {
    id: &'a TodoId,
    group: Group<'a>,
}

/// A store's plan as the kernel values it: the tree, each leaf's course, and for each leaf the
/// objectives that name it and the answer of its course now.
pub struct Planned {
    pub tree: Expanded,
    pub situations: Situations,
    pub actions: Actions,
    pub leaves: BTreeMap<TodoId, (BTreeSet<TodoId>, Answer)>,
}

impl Planned {
    /// The plan of the store whose open todos are `open`, with their records, each course read
    /// at `now` against `env`; `None` where the store has no root. The leaves are the todos that
    /// the tree reaches and whose fulfillment now is a number; an objective is no leaf.
    #[must_use]
    pub fn of(open: &[(&Entry, &Authored)], env: &Env, now: Instant) -> Option<Planned> {
        let Grown { tree, labels, .. } = Grown::of(open)?;
        let mut live = Vec::new();
        let mut leaves = BTreeMap::new();
        for (entry, record) in open {
            // A situation has a level and no price: it is no leaf, and a reference to it reads `∅`.
            if record.payload.role() == Role::Situation {
                continue;
            }
            let (Some(groups), Some(course)) = (labels.get(entry.key.as_str()), course(entry, now))
            else {
                continue;
            };
            let answer = course.answer(now, env);
            live.push((key(entry.key.as_str()), Leaf::Live(course)));
            let groups = groups.iter().map(|group| (*group).clone()).collect();
            leaves.insert(entry.key.clone(), (groups, answer));
        }
        // `leaves` builds its levels from 1, so it refuses no input.
        let (situations, actions) = plan::leaves(live).ok()?;
        Some(Planned {
            tree,
            situations,
            actions,
            leaves,
        })
    }

    #[must_use]
    pub fn valued<'a>(&'a self, env: &'a Env, now: Instant) -> plan::Objective<'a> {
        plan::Objective {
            tree: &self.tree,
            situations: &self.situations,
            actions: &self.actions,
            env,
            now,
            exponent: PLAN_EXPONENT,
        }
    }
}

/// The tree of a store that has a root: the objectives it inlines, and the objectives that name
/// each leaf.
pub struct Grown<'a> {
    pub tree: Expanded,
    pub objectives: BTreeSet<&'a str>,
    pub labels: BTreeMap<&'a str, BTreeSet<&'a TodoId>>,
}

impl<'a> Grown<'a> {
    /// The tree of the store whose open todos are `open`; `None` where the store has no root: no
    /// objective that no objective names, or several.
    #[must_use]
    pub fn of(open: &[(&'a Entry, &'a Authored)]) -> Option<Grown<'a>> {
        let objectives: BTreeMap<&str, Objective<'_>> = open
            .iter()
            .filter_map(|(entry, record)| {
                if record.payload.role() != Role::Component {
                    return None;
                }
                let group = Group::of(&record.payload.spec)?;
                Some((
                    entry.key.as_str(),
                    Objective {
                        id: &entry.key,
                        group,
                    },
                ))
            })
            .collect();
        let root = objectives.get(group::root_of(
            objectives
                .iter()
                .map(|(id, objective)| (*id, &objective.group)),
        )?)?;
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
        .map(|(leaf, (groups, answer))| {
            let price = match answer {
                Answer::Ongoing(_) => {
                    Price::Open(valued.price(plan, &key(leaf.as_str()), Against::EveryOtherDone))
                }
                Answer::Missed(reading) => Price::Missed(*reading),
            };
            (
                leaf.clone(),
                Priced {
                    price,
                    groups: groups.clone(),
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
    labels: BTreeMap<&'a str, BTreeSet<&'a TodoId>>,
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
            .map(|member| {
                let below = match objectives.get(member.id) {
                    Some(inner) if !self.path.contains(&member.id) => self.of(inner),
                    Some(_) | None => {
                        self.reached
                            .labels
                            .entry(member.id)
                            .or_default()
                            .insert(objective.id);
                        reference(member.id)
                    }
                };
                Member {
                    weight: member.weight,
                    term: match member.offset {
                        Some(delta) => offset(delta, below),
                        None => below,
                    },
                }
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
/// fulfillment now is a number. A one-shot function, the deadline a record states, is missable at
/// its end date; any other function, a recurring one included, is late and never missed.
fn course(entry: &Entry, now: Instant) -> Option<Course> {
    entry.value().ok().flatten()?;
    match entry.linked().at(now) {
        fpl::Standing::Term(closed) => Some(match Stated::of_term(&closed.term()) {
            Some(Stated::Decay { end_date, .. }) => Course::Missable {
                term: closed.clone(),
                deadline: end_date,
            },
            Some(Stated::Flat { .. }) | None => Course::Open(closed.clone()),
        }),
        fpl::Standing::OnLoop | fpl::Standing::Unknown(_) => None,
    }
}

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

/// `below` under the kernel's `Offset`, as the Prodrome's `Group::term_with` puts it around an edge.
fn offset(delta: f64, below: Expanded) -> Expanded {
    Expanded::new(ExpandedF::Kernel(KernelF::Offset { delta, term: below }))
}
