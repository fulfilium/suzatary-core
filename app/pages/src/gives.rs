// A todo's moves as typed: the situations picked, and a date. What is typed is read when the form
// is sent.

use std::collections::BTreeSet;

use chrono::NaiveDate;
use components::{Go, Role, Switch, toggle};
use suzatary_api::wire::Gives;
use suzatary_base::day::parse_day;
use suzatary_base::term_json;
use suzatary_record::level::Level;
use suzatary_todo::wire::todo::{Authored, Entry, EntryState};
use viewtree::{Node, view};

use crate::form::{self, Refusal};
use crate::todo::{MovesMsg, Msg};
use crate::todoparts::kind;
use viewtree::Attr::Type;
use viewtree::kit::para;

/// What a person types for a todo's moves; the moves it has now are not shown here.
#[derive(Debug, Clone, Default)]
pub(crate) struct Giving {
    picked: BTreeSet<String>,
    pub(crate) due: String,
    pub(crate) said: Refusal,
}

/// The level a person judged, where the record holds one.
pub(crate) fn judged(authored: &Authored) -> Option<f64> {
    let term = term_json::from_json(authored.spec.as_deref()?).ok()?;
    Level::judged(&term)
}

/// The open situations whose level a person judged: the ones a move may name.
pub(crate) fn situations(entries: &[Entry]) -> Vec<String> {
    entries
        .iter()
        .filter(|e| e.state == EntryState::Open)
        .filter(|e| {
            e.authored
                .as_ref()
                .is_some_and(|a| kind(a) == "situation" && judged(a).is_some())
        })
        .map(|e| e.todo.clone())
        .collect()
}

impl Giving {
    /// A situation picked, or taken off again.
    pub(crate) fn pick(&mut self, situation: String) {
        if !self.picked.remove(&situation) {
            self.picked.insert(situation);
        }
    }

    /// The day typed, where it is one: the todo has a date.
    fn dated(&self) -> Option<NaiveDate> {
        parse_day(&self.due).ok()
    }

    /// The moves given and the day typed, in the words of whatever is refused.
    pub(crate) fn read(&self) -> Result<(Vec<Gives>, Option<String>), String> {
        let gives: Vec<Gives> = self
            .picked
            .iter()
            .map(|situation| Gives {
                situation: situation.clone(),
            })
            .collect();
        let due = match self.due.trim() {
            "" => None,
            _ if self.dated().is_some() => Some(self.due.trim().to_owned()),
            _ => return Err("Pick a date, or leave the date empty.".to_owned()),
        };
        if gives.is_empty() && due.is_none() {
            return Err("Pick a situation to move, or a date.".to_owned());
        }
        Ok((gives, due))
    }

    pub(crate) fn view(&self, situations: &[String], today: NaiveDate) -> Node<Msg> {
        let pick = |situation: &String| {
            let id = situation.clone();
            let on = Switch::from(self.picked.contains(situation));
            toggle(
                Role::Switch,
                situation.as_str(),
                on,
                Go::Act(Msg::Moves(MovesMsg::Pick(id))),
            )
        };
        view! { Div "pickerhead draftform" [
            para("meta", "Each situation picked is fed by this todo. Leave out what stays as it is."),
            (!situations.is_empty()).then(|| view! { Div "chipfield" [
                para("chipprompt", "Situations"),
                view! { Div "chiprow" [situations.iter().map(pick).collect::<Vec<_>>()] },
            ] }),
            form::day("give-due", "Date", Some(today), &self.due, &self.said, |d| Msg::Moves(MovesMsg::Due(d)), Msg::Moves(MovesMsg::Send)),
            view! { Button "addbtn" {Type => "button"} @click(Msg::Moves(MovesMsg::Send)) ["Set moves"] },
            self.said.view(),
        ] }
    }
}
