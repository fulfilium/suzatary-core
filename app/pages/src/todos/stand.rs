//! "How things stand": the goals as a tree, each with its level now and what is planned for it.

use components::{Disclosure, Fold, Header};
use suzatary_record::role::SITUATION;
use suzatary_todo::one_store::Top;
use suzatary_todo::wire::todo::{Entry, Fulfillment};
use viewtree::Attr::Data;
use viewtree::kit::para;
use viewtree::node::Never;
use viewtree::{Node, view};

use super::rows::{Shown, Spot, Within};
use super::{Model, Msg, Stop};
use crate::chrome::{percent, pie};
use crate::groups::Groups;
use crate::held::Folded;
use crate::level::now_of;
use crate::part::{PieKind, PieMotion};
use crate::todoparts::{headline, is_open, kind};

/// One goal of the tree, under the goals that count it.
#[derive(Debug, Clone)]
struct Goal<'a> {
    entry: &'a Entry,
    /// The ids from the top to this goal, each after a `/`: a goal two groups count stands twice.
    place: String,
}

fn level(e: &Entry) -> Option<f64> {
    match e.value {
        Some(Fulfillment::Number(level)) => Some(level),
        Some(Fulfillment::Absent(_)) | None => None,
    }
}

fn is_situation(e: &Entry) -> bool {
    e.authored.as_ref().is_some_and(|a| kind(a) == SITUATION)
}

fn is_goal(groups: &Groups, e: &Entry) -> bool {
    is_open(e) && (groups.holds(&e.todo) || is_situation(e))
}

/// The one goal every other goal counts towards, where there is one.
fn root(fold: &Folded) -> Option<&Entry> {
    match fold.groups().top() {
        Top::One(id) => fold.entry(id.as_str()),
        Top::NoGoals | Top::Unranked(_) => None,
    }
}

/// The goals `within` counts, in its own order. A goal that would count itself is left out.
fn counted<'a>(fold: &'a Folded, group: &str, within: &str) -> Vec<Goal<'a>> {
    fold.groups()
        .members(group)
        .iter()
        .filter(|id| !within.split('/').any(|above| above == id.as_str()))
        .filter_map(|id| fold.entry(id))
        .filter(|e| is_goal(fold.groups(), e))
        .map(|entry| Goal {
            entry,
            place: format!("{within}/{}", entry.todo),
        })
        .collect()
}

/// The goal the heading speaks for, and the lines under it: what that goal counts, then every goal no group counts. A
/// goal every other counts towards is the heading's only where it counts another goal; else it is a line.
fn first(fold: &Folded) -> (Option<&Entry>, Vec<Goal<'_>>) {
    let under = root(fold).map(|top| (top, counted(fold, &top.todo, &format!("t:{}", top.todo))));
    let (head, under) = match under {
        Some((top, goals)) if !goals.is_empty() => (Some(top), goals),
        Some(_) | None => (None, Vec::new()),
    };
    let loose = fold
        .entries
        .iter()
        .filter(|e| is_goal(fold.groups(), e) && head.is_none_or(|head| head.todo != e.todo))
        .filter(|e| fold.groups().holding(&e.todo).next().is_none())
        .map(|entry| Goal {
            entry,
            place: format!("t:/{}", entry.todo),
        });
    (head, under.into_iter().chain(loose).collect())
}

/// Whether finishing the todo raises `goal`, or `goal` counts it.
fn serves(groups: &Groups, shown: &Shown<'_>, goal: &str) -> bool {
    let todo = &shown.entry().todo;
    shown
        .works()
        .iter()
        .any(|work| work.goals.iter().any(|does| does.goal == goal))
        || groups.members(goal).contains(todo)
}

impl Model {
    /// The lines and rows of the tree that are drawn, as the keyboard walks them.
    pub(super) fn stand_stops(&self, fold: &Folded, planned: &[Shown<'_>]) -> Vec<(String, Stop)> {
        first(fold)
            .1
            .iter()
            .flat_map(|goal| self.goal_stops(fold, goal, planned))
            .collect()
    }

    fn goal_stops(
        &self,
        fold: &Folded,
        goal: &Goal<'_>,
        planned: &[Shown<'_>],
    ) -> Vec<(String, Stop)> {
        let line = (goal.place.clone(), Stop::Line(goal.place.clone()));
        let below = match self.fold_of(&goal.place) {
            Fold::Shut => Vec::new(),
            Fold::Open => {
                let rows = planned
                    .iter()
                    .filter(|shown| serves(fold.groups(), shown, &goal.entry.todo))
                    .map(|shown| Spot::new(&goal.place, &shown.entry().todo))
                    .map(|spot| (spot.key(), Stop::Row(spot)));
                counted(fold, &goal.entry.todo, &goal.place)
                    .iter()
                    .flat_map(|below| self.goal_stops(fold, below, planned))
                    .chain(rows)
                    .collect()
            }
        };
        std::iter::once(line).chain(below).collect()
    }

    /// The part, where the store has a goal. `planned` is every action still to do, in the page's order.
    pub(super) fn stand(&self, fold: &Folded, planned: &[Shown<'_>]) -> Option<Node<Msg>> {
        let (head, goals) = first(fold);
        let overall = head.and_then(level);
        if goals.is_empty() {
            return None;
        }
        Some(view! { Section "stand" [
            view! { H2 "standhead" ["How things stand", overall.map(|level| view! { Span "goallevels" [percent(level)] })] },
            view! { Div "standlines" => goals.iter().map(|goal| (goal.place.clone(), self.goal(fold, goal, planned))) },
        ] })
    }

    fn goal(&self, fold: &Folded, goal: &Goal<'_>, planned: &[Shown<'_>]) -> Node<Msg> {
        let e = goal.entry;
        let shares: Vec<Node<Never>> = level(e)
            .into_iter()
            .map(|share| pie(share, PieKind::Judgement, PieMotion::Settles))
            .collect();
        let title = vec![
            view! { Span "goalpie" [shares] },
            view! { Span "goalname" [headline(e)] },
            view! { Span "goallevels" [level(e).map(percent)] },
        ];
        let said = match level(e) {
            Some(share) => format!("{} {}", headline(e), percent(share)),
            None => headline(e),
        };
        let open = self.fold_of(&goal.place);
        Disclosure::new(Header::drawn(said, title), open, format!("body-{}", goal.place))
            .with_button([(Data("field"), goal.place.clone()), (Data("todo"), e.todo.clone())])
            .drawn("goal", Msg::Fold(goal.place.clone(), open.flip()), || {
                let below = counted(fold, &e.todo, &goal.place);
                let rows: Vec<(String, Node<Msg>)> = planned
                    .iter()
                    .filter(|shown| serves(fold.groups(), shown, &e.todo))
                    .map(|shown| self.row(&goal.place, shown, Within::Goal(&e.todo)))
                    .collect();
                [
                    (below.is_empty() && rows.is_empty()).then(|| para("nothingplanned", "Nothing planned")),
                    (!below.is_empty()).then(|| view! { Div "standlines" => below.iter().map(|goal| (goal.place.clone(), self.goal(fold, goal, planned))) }),
                    (!rows.is_empty()).then(|| view! { Ul "unfolding" => rows }),
                    (self.writes() && is_situation(e)).then(|| self.level.view(&e.todo, now_of(e)).map(Msg::Level)),
                ]
                .into_iter()
                .flatten()
                .collect()
            })
    }
}
