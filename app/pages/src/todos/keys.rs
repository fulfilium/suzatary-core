//! What can be done on Todos, from where the cursor stands.

use components::{Can, Offers, Verb, offers};
use suzatary_todo::wire::todo::Entry;
use viewtree::Stroke::Char;

use super::late::{Closing, LateMsg};
use super::{Model, Msg, Search, Spot, Stop, Todos};
use crate::keys::Offered;
use crate::todoparts::{self as parts, applicable, finish};

const ADD: Verb = Verb::new("New todo", &[Char('n')]);
const FIND: Verb = Verb::new("Search todos", &[Char('/')]);
const DONE: Verb = Verb::new("Done", &[Char('c')]);
const CANCEL: Verb = Verb::new("Cancel", &[Char('x')]);

const NO_TODOS: &str = "There are no todos to move to";
const NOT_READ: &str = "The todos are still loading";
const NO_ROW: &str = "Choose a row first";
const NO_TODO: &str = "Choose a todo first";
const READ_ONLY: &str = "This page can only be read";

#[derive(Clone, Copy, Debug)]
pub enum End {
    First,
    Last,
}

impl Offered for Todos {
    fn offers(m: &Model) -> Offers<Msg> {
        // The places are ordered at a draw only while the cursor stands in them. A phone has none.
        let stops = if m.cursor.is_empty() {
            Vec::new()
        } else {
            m.stops()
        };
        let here = stops.iter().position(|(k, _)| *k == m.cursor);
        let stop = here.map(|i| &stops[i].1);
        let none = m.fold.as_ref().map_or(NOT_READ, |_| NO_TODOS);
        if m.cursor.is_empty() {
            m.entering()
        } else {
            Model::moving(&stops, here, none)
        }
        .then(Model::opening(stop))
        .then(m.making())
        .then(m.closing(stop))
        .then(m.closed())
    }
}

impl Model {
    fn moving(stops: &[(String, Stop)], here: Option<usize>, none: &str) -> Offers<Msg> {
        let to = |index: Option<usize>| -> Can<Msg> {
            match index.and_then(|i| stops.get(i)) {
                Some((key, _)) => Can::now(Msg::Cursor(key.clone())),
                None => Can::not(none),
            }
        };
        let last = stops.len().checked_sub(1);
        offers![
            Verb::NEXT => to(here.map_or(Some(0), |i| last.map(|l| (i + 1).min(l)))),
            Verb::PREVIOUS => to(here.map_or(last, |i| Some(i.saturating_sub(1)))),
        ]
    }

    /// With no cursor yet, the moves bring it onto the page.
    fn entering(&self) -> Offers<Msg> {
        let to = |end| match &self.fold {
            None => Can::not(NOT_READ),
            Some(_) if self.entries().is_empty() => Can::not(NO_TODOS),
            Some(_) => Can::now(Msg::Enter(end)),
        };
        offers![Verb::NEXT => to(End::First), Verb::PREVIOUS => to(End::Last)]
    }

    fn opening(stop: Option<&Stop>) -> Offers<Msg> {
        let (open, back) = match stop {
            Some(Stop::Row(spot)) => (Can::now(Msg::Open(spot.clone())), Can::now(Msg::Close)),
            Some(Stop::Line(place)) => (
                Can::now(Msg::Fold(place.clone(), components::Fold::Open)),
                Can::now(Msg::Fold(place.clone(), components::Fold::Shut)),
            ),
            None => (Can::not(NO_ROW), Can::not(NO_ROW)),
        };
        offers![Verb::OPEN => open, Verb::BACK => back]
    }

    fn making(&self) -> Offers<Msg> {
        let add = if self.writes() {
            Can::now(Msg::Raise)
        } else {
            Can::not(READ_ONLY)
        };
        offers![ADD => add, FIND => Can::now(Msg::Look)]
    }

    /// What closes and reopens the todo under the cursor.
    fn closing(&self, stop: Option<&Stop>) -> Offers<Msg> {
        let todo = match stop {
            Some(Stop::Row(Spot { todo, .. })) => self.entry(todo),
            Some(Stop::Line(_)) | None => None,
        };
        let on = |msg: fn(String) -> Msg| -> Can<Msg> {
            match todo {
                _ if !self.writes() => Can::not(READ_ONLY),
                Some(e) => Can::now(msg(e.todo.clone())),
                None => Can::not(NO_TODO),
            }
        };
        let act = |verb: fn(&Entry) -> parts::Verb| -> Can<Msg> {
            match todo {
                _ if !self.writes() => Can::not(READ_ONLY),
                None => Can::not(NO_TODO),
                Some(e) if !applicable(e).contains(&verb(e)) => {
                    Can::not("This todo is already closed")
                }
                Some(e) => Can::now(match (verb(e), self.missed_on(&e.todo)) {
                    (parts::Verb::Done, Some(day)) => Msg::Late(LateMsg::Ask {
                        todo: e.todo.clone(),
                        what: Closing::Done,
                        day,
                    }),
                    (verb, _) => Msg::Act(e.todo.clone(), verb),
                }),
            }
        };
        offers![
            DONE => act(finish),
            CANCEL => act(|_| parts::Verb::Cancel),
            Verb::UNDO => on(Msg::UndoLast),
            Verb::REDO => on(Msg::Redo),
        ]
    }

    /// Escape, where something is open for it to close.
    fn closed(&self) -> Offers<Msg> {
        if self.opened.is_some() || self.search != Search::Shut || !self.cursor.is_empty() {
            offers![Verb::CLOSE => Can::now(Msg::Escape)]
        } else {
            Offers::default()
        }
    }
}
