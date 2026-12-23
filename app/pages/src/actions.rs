//! What a store's open actions are to a person: what to do next, what is past its deadline, and
//! what waits on another todo. The three are one order, `suzatary todos open`'s, filtered; no
//! caller sorts them again.

use std::cmp::Ordering;

use suzatary_plan::listed::by_number;
use suzatary_record::role::SITUATION;
use suzatary_record::wire::work::Work;
use suzatary_todo::wire::todo::{Entry, Fulfillment};

use crate::held::Folded;
use crate::todoparts::{is_open, kind};

/// An action that can be done now.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Next<'a> {
    pub(crate) entry: &'a Entry,
    /// What it does for its goals: one reading, or one for each side of a conflict.
    pub(crate) works: &'a [Work],
    /// The open todos that wait on it.
    pub(crate) lets: &'a [String],
}

/// An action whose last day has passed. It is closed by saying what happened, never by one tap.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Past<'a> {
    pub(crate) entry: &'a Entry,
    pub(crate) works: &'a [Work],
    /// Its last day, `YYYY-MM-DD`; the latest of a conflict's.
    pub(crate) due: &'a str,
}

/// An action that waits on another open todo of the store.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Waiting<'a> {
    pub(crate) entry: &'a Entry,
    pub(crate) works: &'a [Work],
    pub(crate) on: &'a [String],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Actions<'a> {
    pub(crate) past: Vec<Past<'a>>,
    pub(crate) next: Vec<Next<'a>>,
    pub(crate) waiting: Vec<Waiting<'a>>,
}

impl<'a> Actions<'a> {
    /// The actions of `fold`, a fold of `chain`, on the owner's day `today` (`YYYY-MM-DD`).
    pub(crate) fn of(fold: &'a Folded, chain: &str, today: &str) -> Actions<'a> {
        let needs = fold.needs(chain);
        let mut actions = Actions::default();
        for entry in ordered(fold, chain) {
            let works = fold.works(&entry.todo);
            let on = needs.on(&entry.todo);
            if let Some(due) = missed(works, today) {
                actions.past.push(Past { entry, works, due });
            } else if on.is_empty() {
                let lets = needs.lets(&entry.todo);
                actions.next.push(Next { entry, works, lets });
            } else {
                actions.waiting.push(Waiting { entry, works, on });
            }
        }
        actions
    }
}

/// The last day of `works`, where every one of them has a day before `today`.
fn missed<'a>(works: &'a [Work], today: &str) -> Option<&'a str> {
    works
        .iter()
        .map(|work| work.due.as_deref())
        .collect::<Option<Vec<&str>>>()?
        .into_iter()
        .max()
        .filter(|due| *due < today)
}

/// Every open action of `fold`, in the order of `suzatary todos open`.
pub(crate) fn ordered<'a>(fold: &'a Folded, chain: &str) -> Vec<&'a Entry> {
    let needs = fold.needs(chain);
    let mut open: Vec<&Entry> = fold
        .entries
        .iter()
        .filter(|e| is_open(e) && !fold.groups().holds(&e.todo))
        .filter(|e| {
            e.authored
                .as_ref()
                .is_some_and(|a| !matches!(kind(a), "decision" | SITUATION))
        })
        .collect();
    open.sort_by(|a, b| {
        let by_need = if needs.prices() {
            let price = |e: &Entry| needs.listed(&e.todo).and_then(|listed| listed.price());
            by_number(price(a), price(b))
        } else {
            by_worth(a, b)
        };
        by_need.then_with(|| a.todo.cmp(&b.todo))
    });
    open
}

/// The order of a store that prices nothing, whose todos stand at their own fulfillment: one that
/// cannot be read as a number, a loop or an unlinked todo, is a fault to see first.
fn by_worth(a: &Entry, b: &Entry) -> Ordering {
    let faulty = |e: &Entry| e.on_loop.is_some() || !e.unlinked.is_empty();
    let value = |e: &Entry| match e.value {
        Some(Fulfillment::Number(value)) => Some(value),
        Some(Fulfillment::Absent(_)) | None => None,
    };
    faulty(b)
        .cmp(&faulty(a))
        .then_with(|| by_number(value(a), value(b)))
}
