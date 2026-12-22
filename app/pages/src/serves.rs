//! What a todo does for its goals, as the form on its page edits it: an edit over the links that stand.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use components::{Field, Go, Heard, Typed, button};
use suzatary_api::wire::{Gives, Moved};
use suzatary_base::day::parse_day;
use suzatary_record::wire::{Does, Work};
use suzatary_todo::wire::todo::{Entry, Fulfillment};
use viewtree::kit::para;
use viewtree::{Node, view};

use crate::form::{self, LINE, Refusal, SEARCH};
use crate::held::Folded;
use crate::todoparts::{headline, is_open, kind};

/// How many goals the form offers before a person types to find one.
const OFFERED: usize = 6;

/// The levels of one goal as typed, in whole percents.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Levels {
    done: String,
    missed: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Change {
    Set(Levels),
    Drop,
}

/// The part of the form that a refusal is about.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Spot {
    Form,
    Due,
    Done(String),
    Missed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Done,
    Missed,
}

#[derive(Debug, Clone)]
pub enum ServesMsg {
    Toggle(bool),
    Due(String),
    Typed {
        goal: String,
        level: Level,
        words: String,
    },
    Find(String),
    Add(String),
    TakeOff(String),
    Send,
}

/// An edit of the links in `served`. `changes` holds a goal only where the edit differs from what stands, so a goal
/// that nobody changed is in nothing that is sent.
#[derive(Debug, Clone)]
pub(crate) struct Serving {
    served: Vec<Does>,
    was_due: String,
    due: String,
    changes: BTreeMap<String, Change>,
    find: String,
    spot: Spot,
    said: Refusal,
}

fn whole(level: f64) -> String {
    format!("{:.0}", level * 100.0)
}

fn percent_of(e: &Entry) -> Option<f64> {
    e.value.and_then(Fulfillment::number)
}

impl Serving {
    pub(crate) fn of(work: Option<&Work>) -> Serving {
        let due = work.and_then(|work| work.due.clone()).unwrap_or_default();
        Serving {
            served: work.map(|work| work.goals.clone()).unwrap_or_default(),
            was_due: due.clone(),
            due,
            changes: BTreeMap::new(),
            find: String::new(),
            spot: Spot::Form,
            said: Refusal::default(),
        }
    }

    pub(crate) fn refuse(&mut self, words: &str) {
        self.refuse_at(Spot::Form, words);
    }

    fn refuse_at(&mut self, spot: Spot, words: &str) {
        self.spot = spot;
        self.said.say(words);
    }

    fn said_at(&self, spot: &Spot) -> Refusal {
        if self.spot == *spot {
            self.said.clone()
        } else {
            Refusal::default()
        }
    }

    fn stands(&self, goal: &str) -> Option<Levels> {
        self.served
            .iter()
            .find(|does| does.goal == goal)
            .map(|does| Levels {
                done: does.done.map(whole).unwrap_or_default(),
                missed: does.missed.map(whole).unwrap_or_default(),
            })
    }

    pub(crate) fn due(&mut self, words: String) {
        self.said.edited();
        self.due = words;
    }

    pub(crate) fn find(&mut self, words: String) {
        self.find = words;
    }

    pub(crate) fn typed(&mut self, goal: String, level: Level, words: String) {
        self.said.edited();
        let stands = self.stands(&goal);
        let mut levels = match self.changes.remove(&goal) {
            Some(Change::Set(levels)) => levels,
            Some(Change::Drop) | None => stands.clone().unwrap_or_default(),
        };
        match level {
            Level::Done => levels.done = words,
            Level::Missed => levels.missed = words,
        }
        if stands.as_ref() != Some(&levels) {
            self.changes.insert(goal, Change::Set(levels));
        }
    }

    /// The field that takes the goal's level, where the goal is new to the todo.
    pub(crate) fn add(&mut self, goal: String) -> Option<String> {
        self.said.edited();
        self.find.clear();
        if self.stands(&goal).is_some() {
            self.changes.remove(&goal);
            return None;
        }
        let field = field_id(Level::Done, &goal);
        self.changes.insert(goal, Change::Set(Levels::default()));
        Some(field)
    }

    pub(crate) fn take_off(&mut self, goal: String) {
        self.said.edited();
        if self.stands(&goal).is_some() {
            self.changes.insert(goal, Change::Drop);
        } else {
            self.changes.remove(&goal);
        }
    }

    /// The edit as the box takes it, or the words that say why it is not one yet.
    pub(crate) fn read(&mut self, todo: &str, rows: Option<&Folded>) -> Result<Moved, String> {
        self.said.edited();
        self.parsed(todo, rows).map_err(|(spot, words)| {
            self.refuse_at(spot, &words);
            words
        })
    }

    /// The field the refusal is about.
    pub(crate) fn asked(&self) -> Option<String> {
        match &self.spot {
            Spot::Form => None,
            Spot::Due => Some("serves-due".to_owned()),
            Spot::Done(goal) => Some(field_id(Level::Done, goal)),
            Spot::Missed(goal) => Some(field_id(Level::Missed, goal)),
        }
    }

    fn parsed(&self, todo: &str, rows: Option<&Folded>) -> Result<Moved, (Spot, String)> {
        let due = if self.due == self.was_due {
            None
        } else if self.due.is_empty() {
            Some("none".to_owned())
        } else {
            let day = parse_day(&self.due)
                .map_err(|_| (Spot::Due, "Give the date as a day.".to_owned()))?;
            Some(day.to_string())
        };
        if !self.due.is_empty()
            && let Some(goal) = self.unsaid()
        {
            let words = "With a date, give the level if it is missed.";
            return Err((Spot::Missed(goal), words.to_owned()));
        }
        let edits = self
            .changes
            .iter()
            .map(|(goal, change)| match change {
                Change::Drop => Ok(Gives::Drop { goal: goal.clone() }),
                Change::Set(levels) => self.set(goal, levels, rows),
            })
            .collect::<Result<Vec<_>, _>>()?;
        if edits.is_empty() && due.is_none() {
            return Err((Spot::Form, "Nothing is changed yet.".to_owned()));
        }
        Ok(Moved {
            todo: todo.to_owned(),
            edits,
            due,
        })
    }

    /// The first goal in the form with no level if missed.
    fn unsaid(&self) -> Option<String> {
        self.goals()
            .find(|goal| match self.changes.get(*goal) {
                Some(Change::Drop) => false,
                Some(Change::Set(levels)) => levels.missed.trim().is_empty(),
                None => self
                    .stands(goal)
                    .is_some_and(|levels| levels.missed.is_empty()),
            })
            .cloned()
    }

    /// The goals in the order the form shows them: those that stand, then those the edit adds.
    fn goals(&self) -> impl Iterator<Item = &String> {
        let added = self
            .changes
            .keys()
            .filter(|goal| self.stands(goal).is_none());
        self.served.iter().map(|does| &does.goal).chain(added)
    }

    fn set(
        &self,
        goal: &str,
        levels: &Levels,
        rows: Option<&Folded>,
    ) -> Result<Gives, (Spot, String)> {
        let at_done = |words: String| (Spot::Done(goal.to_owned()), words);
        let at_missed = |words: &str| (Spot::Missed(goal.to_owned()), words.to_owned());
        let done = form::percent(&levels.done).map_err(|words| at_done(words.to_owned()))?;
        if let Some(now) = self.now(goal, rows)
            && f64::from(done) <= (now * 100.0).round()
        {
            let now = whole(now);
            return Err(at_done(format!(
                "At {now}% now, so once done it must be above {now}%."
            )));
        }
        let missed = if self.due.is_empty() {
            None
        } else {
            Some(form::percent(&levels.missed).map_err(at_missed)?)
        };
        if missed.is_some_and(|missed| missed > done) {
            return Err(at_missed("If missed cannot be above once done."));
        }
        Ok(Gives::Set {
            goal: goal.to_owned(),
            done,
            missed,
        })
    }

    fn now(&self, goal: &str, rows: Option<&Folded>) -> Option<f64> {
        match self.served.iter().find(|does| does.goal == goal) {
            Some(does) => does.now,
            None => percent_of(rows?.entry(goal)?),
        }
    }

    /// The goals that take a link and are not in the form, whose title holds what is typed.
    fn offered<'a>(&self, todo: &str, rows: &'a Folded) -> Vec<&'a Entry> {
        let sought = self.find.trim().to_lowercase();
        rows.entries
            .iter()
            .filter(|e| is_open(e) && e.todo != todo)
            .filter(|e| e.authored.as_ref().is_some_and(|a| kind(a) == "situation"))
            .filter(|e| percent_of(e).is_some_and(|now| (now * 100.0).round() < 100.0))
            .filter(|e| !rows.groups().holds(&e.todo))
            .filter(|e| self.stands(&e.todo).is_none() && !self.changes.contains_key(&e.todo))
            .filter(|e| headline(e).to_lowercase().contains(&sought) || e.todo.contains(&sought))
            .collect()
    }

    pub(crate) fn view(
        &self,
        todo: &str,
        rows: Option<&Folded>,
        today: NaiveDate,
    ) -> Node<ServesMsg> {
        let goals: Vec<Node<ServesMsg>> = self.goals().map(|goal| self.goal(goal, rows)).collect();
        view! { Div "pickerhead draftform" [
            form::day("serves-due", "Due", Some(today), &self.due, &self.said_at(&Spot::Due), ServesMsg::Due, ServesMsg::Send),
            goals.is_empty().then(|| para("meta", "It serves no goal yet.")),
            goals,
            rows.map(|rows| self.adding(todo, rows)),
            view! { Div "servessave" [button("Save", Go::Act(ServesMsg::Send))] },
            self.said_at(&Spot::Form).view(),
        ] }
    }

    fn goal(&self, goal: &str, rows: Option<&Folded>) -> Node<ServesMsg> {
        let title = rows
            .and_then(|rows| rows.entry(goal))
            .map_or_else(|| goal.to_owned(), headline);
        let levels = match self.changes.get(goal) {
            Some(Change::Drop) => {
                return view! { Div "servesgoal" [
                    view! { Div "serveshead" [
                        view! { Div "servestitle" [title, para("meta", "Leaves when you save.")] },
                        button("Keep", Go::Act(ServesMsg::Add(goal.to_owned()))),
                    ] },
                ] };
            }
            Some(Change::Set(levels)) => levels.clone(),
            None => self.stands(goal).unwrap_or_default(),
        };
        let now = self.now(goal, rows).map_or_else(
            || "no level".to_owned(),
            |now| format!("{}% now", whole(now)),
        );
        let missed = (!self.due.is_empty()).then(|| {
            let said = self.said_at(&Spot::Missed(goal.to_owned()));
            level("If missed, %", Level::Missed, goal, &levels.missed, &said)
        });
        let said = self.said_at(&Spot::Done(goal.to_owned()));
        view! { Div "servesgoal" [
            view! { Div "serveshead" [
                view! { Div "servestitle" [title, para("meta", now)] },
                button("Take off", Go::Act(ServesMsg::TakeOff(goal.to_owned()))),
            ] },
            view! { Div "draftrow" [
                level("Once done, %", Level::Done, goal, &levels.done, &said),
                missed,
            ] },
        ] }
    }

    fn adding(&self, todo: &str, rows: &Folded) -> Node<ServesMsg> {
        let offered = self.offered(todo, rows);
        let more = offered.len().saturating_sub(OFFERED);
        let picks: Vec<Node<ServesMsg>> = offered
            .iter()
            .take(OFFERED)
            .map(|e| button(headline(e), Go::Act(ServesMsg::Add(e.todo.clone()))))
            .collect();
        let none = picks.is_empty();
        view! { Div "servesadd" [
            form::field(&Field::new("serves-find", "Add a goal", SEARCH, self.find.as_str()).prompt("Find a goal"), &self.find, ServesMsg::Find),
            none.then(|| para("meta", "No other goal takes a link.")),
            view! { Div "servespicks" [picks] },
            (more > 0).then(|| para("meta", format!("{more} more. Type to find one."))),
        ] }
    }
}

fn field_id(level: Level, goal: &str) -> String {
    match level {
        Level::Done => format!("serves-done-{goal}"),
        Level::Missed => format!("serves-missed-{goal}"),
    }
}

fn level(label: &str, level: Level, goal: &str, v: &str, said: &Refusal) -> Node<ServesMsg> {
    let (goal, stands) = (goal.to_owned(), v.to_owned());
    let field = Field::new(field_id(level, &goal), label, LINE, v).said(said.said());
    form::heard(&field, move |heard| match heard {
        Heard::Typed(Typed(words)) => ServesMsg::Typed {
            goal: goal.clone(),
            level,
            words,
        },
        Heard::Enter => ServesMsg::Send,
        Heard::Escape => ServesMsg::Typed {
            goal: goal.clone(),
            level,
            words: stands.clone(),
        },
    })
}
