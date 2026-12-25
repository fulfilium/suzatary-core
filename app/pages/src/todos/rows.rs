//! One todo as a row: what it asks, what it does for its goals, and what can be done with it.

use chrono::NaiveDate;
use components::{Disclosure, Fold, Go, Header, Tick, button, checkbox, unfolds};
use suzatary_base::reference::Reference;
use suzatary_record::wire::{Does, Work};
use suzatary_todo::wire::todo::{Entry, EntryState};
use viewtree::Attr::{AriaLabel, Class, Data, Title};
use viewtree::node::Never;
use viewtree::{Node, view};

use super::{Model, Msg, acts_field, measured_chip};
use crate::actions::{Next, Past, Waiting};
use crate::chrome::{chip, rich};
use crate::pile::{Placed, Why};
use crate::places::Place as To;
use crate::todoparts::{self as parts, Verb, applicable, conflicts, finish, headline, is_open};

/// A shut row says its todo's first goals; the open row says all.
const GOALS_SHOWN: usize = 2;

/// A row on the page: the list it stands in, and its todo. One todo can stand in two lists.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Spot {
    pub(crate) place: String,
    pub(crate) todo: String,
}

impl Spot {
    #[must_use]
    pub fn new(place: &str, todo: &str) -> Spot {
        Spot {
            place: place.to_owned(),
            todo: todo.to_owned(),
        }
    }

    /// The name of its title's button on the page.
    pub(super) fn key(&self) -> String {
        format!("{}|{}", self.place, self.todo)
    }
}

/// A todo as the list it stands in knows it.
#[derive(Debug, Clone)]
pub(super) enum Shown<'a> {
    Next(Next<'a>),
    Past(Past<'a>),
    Waiting(Waiting<'a>),
    /// No action: a goal, or a todo already settled. Only the search finds one.
    Other(&'a Entry),
}

impl<'a> Shown<'a> {
    pub(super) fn entry(&self) -> &'a Entry {
        match self {
            Shown::Next(Next { entry, .. })
            | Shown::Past(Past { entry, .. })
            | Shown::Waiting(Waiting { entry, .. })
            | Shown::Other(entry) => entry,
        }
    }

    pub(super) fn works(&self) -> &'a [Work] {
        match self {
            Shown::Next(Next { works, .. })
            | Shown::Past(Past { works, .. })
            | Shown::Waiting(Waiting { works, .. }) => works,
            Shown::Other(_) => &[],
        }
    }
}

/// What the row stands under, whose name it does not say again.
#[derive(Debug, Clone, Copy)]
pub(super) enum Within<'a> {
    List,
    Goal(&'a str),
}

/// A day as a person says it from `today`: a weekday within the week, else its date.
pub(super) fn day_words(day: NaiveDate, today: NaiveDate) -> String {
    match (day - today).num_days() {
        0 => "today".to_owned(),
        1 => "tomorrow".to_owned(),
        2..=6 => day.format("%A").to_string(),
        far if far.abs() < 330 => day.format("%-d %b").to_string(),
        _ => day.format("%-d %b %Y").to_string(),
    }
}

impl Model {
    pub(super) fn name_of(&self, todo: &str) -> String {
        self.entry(todo).map_or_else(|| todo.to_owned(), headline)
    }

    fn names_of(&self, todos: &[String]) -> String {
        todos
            .iter()
            .map(|todo| self.name_of(todo))
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub(super) fn row(
        &self,
        place: &str,
        shown: &Shown<'_>,
        within: Within<'_>,
    ) -> (String, Node<Msg>) {
        let e = shown.entry();
        let spot = Spot::new(place, &e.todo);
        let key = spot.key();
        let fold = Fold::of_open(self.opened.as_ref() == Some(&spot));
        let lead = match shown {
            Shown::Next(_) | Shown::Waiting(_) if self.writes() => Some(checkbox(
                format!("Done: {}", headline(e)),
                Tick::Off,
                Msg::Act(e.todo.clone(), finish(e)),
            )),
            Shown::Next(_) | Shown::Waiting(_) | Shown::Past(_) | Shown::Other(_) => None,
        };
        let foot = match shown {
            Shown::Past(past) if self.writes() => self.late_view(past),
            Shown::Past(_) | Shown::Next(_) | Shown::Waiting(_) | Shown::Other(_) => Vec::new(),
        };
        let opening = Disclosure::new(
            Header::drawn(headline(e), vec![parts::title(Some(e), &e.todo)]),
            fold,
            format!("row-{key}"),
        )
        .with_button([
            (Data("field"), key.clone()),
            (Data("key"), key.clone()),
            (Data("todo"), e.todo.clone()),
        ]);
        let row = unfolds(opening).foot(foot);
        let row = match lead {
            Some(control) => row.lead(control),
            None => row,
        };
        let row = self
            .facts(shown, within, fold)
            .into_iter()
            .fold(row, |row, (key, line)| row.fact(&key, line));
        (key, row.draw(Msg::Tap(spot), || self.opened_row(e)))
    }

    /// The lines under the title, in the order a person needs them.
    fn facts(
        &self,
        shown: &Shown<'_>,
        within: Within<'_>,
        fold: Fold,
    ) -> Vec<(String, Node<Never>)> {
        let e = shown.entry();
        let mut lines: Vec<(String, Node<Never>)> = Vec::new();
        let today = self.today();
        let day = |due: &str| {
            due.parse::<NaiveDate>()
                .map_or_else(|_| due.to_owned(), |due| day_words(due, today))
        };
        match shown {
            Shown::Past(past) => lines.push(line(
                "due",
                "rowdue missed",
                &format!("Was due {}", day(past.due)),
            )),
            Shown::Next(_) | Shown::Waiting(_) => {
                // A conflict is as urgent as its most urgent side.
                if let Some(due) = shown.works().iter().filter_map(|w| w.due.as_deref()).min() {
                    lines.push(line("due", "rowdue", &format!("Due {}", day(due))));
                }
            }
            Shown::Other(e) => lines.push(line(
                "state",
                "",
                match e.state {
                    EntryState::Open => "a goal",
                    EntryState::Completed => "done",
                    EntryState::Cancelled => "cancelled",
                },
            )),
        }
        let chips: Vec<Node<Never>> = [
            e.unconfirmed.then(|| view! { Span "chip prov" {Title => "Not confirmed yet. The list shows its words; open it to read what was written and confirm it."} ["unconfirmed"] }),
            (!conflicts(e).is_empty()).then(|| chip("conflict", "prov")),
            measured_chip(e),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !chips.is_empty() {
            lines.push(("chips".to_owned(), view! { Div [chips] }));
        }
        let waiting_on = e.authored.as_ref().map_or("", |a| a.waiting_on.as_str());
        // A lone reference is a todo, which the line below names by its title while it is open.
        if is_open(e) && !waiting_on.is_empty() && waiting_on.parse::<Reference>().is_err() {
            lines.push(line("words", "", &format!("Waits on: {waiting_on}")));
        }
        match shown {
            Shown::Next(Next { lets, .. }) if !lets.is_empty() => {
                lines.push(line(
                    "lets",
                    "rownamed",
                    &format!("Lets you: {}", self.names_of(lets)),
                ));
            }
            Shown::Waiting(waiting) => {
                lines.push(line(
                    "on",
                    "rownamed",
                    &format!("Waits on: {}", self.names_of(waiting.on)),
                ));
            }
            Shown::Next(_) | Shown::Past(_) | Shown::Other(_) => {}
        }
        lines.extend(self.goal_lines(shown, within, fold));
        if let Some(Placed::Back(Why::Refused(why) | Why::Unmade(why))) = self.placed(e) {
            lines.push(line(
                "refused",
                "rowrefused",
                &format!("Not taken by the box: {why}"),
            ));
        }
        lines
    }

    fn goal_lines(
        &self,
        shown: &Shown<'_>,
        within: Within<'_>,
        fold: Fold,
    ) -> Vec<(String, Node<Never>)> {
        let words = match shown {
            Shown::Past(_) => Does::looking_back,
            Shown::Next(_) | Shown::Waiting(_) => Does::words,
            Shown::Other(_) => return Vec::new(),
        };
        let goals: Vec<&Does> = shown.works().iter().flat_map(|work| &work.goals).collect();
        if goals.is_empty() {
            return self.counted_by(shown.entry(), within);
        }
        let few = match fold {
            Fold::Open => goals.len(),
            Fold::Shut => GOALS_SHOWN,
        };
        let more = goals.len().saturating_sub(few);
        let mut lines: Vec<(String, Node<Never>)> = goals
            .into_iter()
            .take(few)
            .enumerate()
            .map(|(i, does)| {
                let name = match within {
                    Within::Goal(goal) if goal == does.goal => None,
                    Within::Goal(_) | Within::List => {
                        Some(view! { Span "goalname" [self.name_of(&does.goal)] })
                    }
                };
                (
                    format!("goal{i}"),
                    view! { Div "goalline" [name, view! { Span "rowlevels" [words(does)] }] },
                )
            })
            .collect();
        if more > 0 {
            lines.push(line("more", "", &format!("and {more} more")));
        }
        lines
    }

    /// The groups that count a todo which moves no goal of its own. They have no level "once done" to give, so none is
    /// printed.
    fn counted_by(&self, e: &Entry, within: Within<'_>) -> Vec<(String, Node<Never>)> {
        let Some(fold) = &self.fold else {
            return Vec::new();
        };
        let mut groups = fold.groups().holding(&e.todo).peekable();
        if groups.peek().is_none() {
            let priced = fold.needs(&self.chain).prices();
            return priced
                .then(|| line("goals", "", "Serves no goal yet"))
                .into_iter()
                .collect();
        }
        groups
            .filter(|group| !matches!(within, Within::Goal(goal) if goal == *group))
            .map(|group| {
                let name = view! { Span "goalname" [self.name_of(group)] };
                (format!("group:{group}"), view! { Div "goalline" [name] })
            })
            .collect()
    }

    fn opened_row(&self, e: &Entry) -> Vec<Node<Msg>> {
        let id = &e.todo;
        let detail = e
            .authored
            .as_ref()
            .filter(|a| !a.detail.is_empty())
            .map(|a| {
                rich(
                    a.rich.detail.drawn().map(|(_, html)| html),
                    &a.detail,
                    "rowdetail",
                )
            });
        let verb = |v: Verb| button(v.label(), Go::Act(Msg::Act(id.clone(), v)));
        let offers = |v: Verb| self.writes() && applicable(e).contains(&v);
        let acts: Vec<Node<Msg>> = [
            offers(Verb::Confirm).then(|| verb(Verb::Confirm)),
            offers(Verb::Reopen).then(|| verb(Verb::Reopen)),
            (self.writes() && is_open(e))
                .then(|| button("Edit", Go::Act(Msg::OpenEdit(id.clone())))),
            Some(button("Open", Go::Link(To::Todo(id).href()))),
            Some(button(
                "Ask",
                Go::Link(To::Ask(&format!("todo:{}/{id}", self.chain)).href()),
            )),
            (self.writes() && is_open(e))
                .then(|| button("Add a step", Go::Act(Msg::Under(id.clone())))),
            // A past row asks what happened, and its "Not done" is this act.
            (offers(Verb::Cancel) && self.missed_on(id).is_none()).then(|| verb(Verb::Cancel)),
        ]
        .into_iter()
        .flatten()
        .collect();
        [
            detail,
            Some(view! { Div "rowacts" {Data("field") => acts_field(id), AriaLabel => "What to do with it"} [acts] }),
            Some(crate::chats::readonly(&self.context.reach)),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

fn line(key: &str, class: &str, words: &str) -> (String, Node<Never>) {
    (key.to_owned(), view! { Div {Class => class} [words] })
}
