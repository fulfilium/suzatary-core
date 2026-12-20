// A todo's moves as typed: the situations picked, a done level for each, and a missed level for
// each once the todo has a date. What is typed is read when the form is sent.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use components::{Component, Field, Heard, Press, Role, Switch, Toggle, Typed};
use suzatary_api::wire::Gives;
use suzatary_base::day::parse_day;
use suzatary_base::term_json;
use suzatary_record::level::Level;
use suzatary_todo::wire::todo::{Entry, EntryState};
use viewtree::{Node, view};

use crate::form;
use crate::todo::{MovesMsg, Msg};
use crate::todoparts::kind;
use viewtree::Attr::Type;
use viewtree::kit::para;

/// The done level a link carries: a link holds no level, so the one the wire asks for is the whole.
const FULL: u8 = 100;

/// The levels typed for one situation, as whole percents.
#[derive(Debug, Clone, Default)]
struct Levels {
    done: String,
    missed: String,
}

/// What a person types for a todo's moves; the moves it has now are not shown here.
#[derive(Debug, Clone, Default)]
pub(crate) struct Giving {
    rows: BTreeMap<String, Levels>,
    pub(crate) due: String,
    pub(crate) said: Option<String>,
}

/// The open situations whose level a person judged: the ones a move may name.
pub(crate) fn situations(entries: &[Entry]) -> Vec<String> {
    entries
        .iter()
        .filter(|e| e.state == EntryState::Open)
        .filter(|e| {
            e.authored.as_ref().is_some_and(|a| {
                kind(a) == "situation"
                    && a.spec
                        .as_deref()
                        .and_then(|spec| term_json::from_json(spec).ok())
                        .is_some_and(|term| Level::written_as(&term))
            })
        })
        .map(|e| e.todo.clone())
        .collect()
}

impl Giving {
    /// A situation picked, or taken off again.
    pub(crate) fn pick(&mut self, situation: String) {
        if self.rows.remove(&situation).is_none() {
            self.rows.insert(situation, Levels::default());
        }
    }

    pub(crate) fn done(&mut self, situation: String, done: String) {
        self.rows.entry(situation).or_default().done = done;
    }

    pub(crate) fn missed(&mut self, situation: String, missed: String) {
        self.rows.entry(situation).or_default().missed = missed;
    }

    /// The day typed, where it is one: the todo has a date.
    fn dated(&self) -> Option<NaiveDate> {
        parse_day(&self.due).ok()
    }

    /// The moves given and the day typed, in the words of whatever is refused. A missed level
    /// typed before the date was taken away is not sent.
    pub(crate) fn read(&self, linked: bool) -> Result<(Vec<Gives>, Option<String>), String> {
        let percent = |what: &str, situation: &str, typed: &str| {
            typed.trim().parse::<u8>().map_err(|_| {
                format!("Give the {what} level of {situation} as a whole percent, from 0 to 100.")
            })
        };
        let dated = self.dated().is_some();
        let gives = self
            .rows
            .iter()
            .map(|(situation, levels)| {
                let missed = match levels.missed.trim() {
                    "" => None,
                    typed if dated => Some(percent("missed", situation, typed)?),
                    _ => None,
                };
                let done = if linked {
                    FULL
                } else {
                    percent("done", situation, &levels.done)?
                };
                Ok(Gives {
                    situation: situation.clone(),
                    done,
                    missed: missed.filter(|_| !linked),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let due = match self.due.trim() {
            "" => None,
            _ if dated => Some(self.due.trim().to_owned()),
            _ => return Err("Pick a date, or leave the date empty.".to_owned()),
        };
        if gives.is_empty() && due.is_none() {
            return Err("Pick a situation to move, or a date.".to_owned());
        }
        Ok((gives, due))
    }

    /// `linked`: the store holds no effects, so a move is a link and holds no level to type.
    pub(crate) fn view(&self, situations: &[String], today: NaiveDate, linked: bool) -> Node<Msg> {
        let pick = |situation: &String| {
            let id = situation.clone();
            let on = Switch::from(self.rows.contains_key(situation));
            Toggle::view(&(), &Toggle::new(Role::Switch, situation.as_str(), on))
                .map(move |Press| Msg::Moves(MovesMsg::Pick(id.clone())))
        };
        let levels = |situation: &String, levels: &Levels| {
            if linked {
                return view! { Div "draftrow" [view! { Span "givesituation" [situation.as_str()] }] };
            }
            let (done, missed) = (situation.clone(), situation.clone());
            view! { Div "draftrow" [
                view! { Span "givesituation" [situation.as_str()] },
                typed(
                    &format!("give-done-{situation}"),
                    &format!("Done level of {situation}, a whole percent"),
                    "done level",
                    &levels.done,
                    move |t| Msg::Moves(MovesMsg::Done(done.clone(), t)),
                ),
                self.dated().map(|_| typed(
                    &format!("give-missed-{situation}"),
                    &format!("Missed level of {situation}, a whole percent"),
                    "missed level",
                    &levels.missed,
                    move |t| Msg::Moves(MovesMsg::Missed(missed.clone(), t)),
                )),
            ] }
        };
        view! { Div "pickerhead draftform" [
            para("meta", if linked {
                "Each situation picked is fed by this todo. Leave out what stays as it is."
            } else {
                "Each situation picked is held at or above its done level once the todo is done. Leave out what stays as it is."
            }),
            (!situations.is_empty()).then(|| view! { Div "chipfield" [
                para("chipprompt", "Situations"),
                view! { Div "chiprow" [situations.iter().map(pick).collect::<Vec<_>>()] },
            ] }),
            self.rows.iter().map(|(situation, l)| levels(situation, l)).collect::<Vec<_>>(),
            form::day("give-due", "Date", Some(today), &self.due, None, |d| Msg::Moves(MovesMsg::Due(d))),
            view! { Button "addbtn" {Type => "button"} @click(Msg::Moves(MovesMsg::Send)) ["Set moves"] },
            form::refusal(self.said.as_deref()),
        ] }
    }
}

/// A line of words whose messages name what it is for.
fn typed(
    id: &str,
    label: &str,
    prompt: &str,
    v: &str,
    make: impl Fn(String) -> Msg + 'static,
) -> Node<Msg> {
    let words = v.to_owned();
    form::heard(
        &Field::new(id, label, form::LINE, v).prompt(prompt),
        move |heard| match heard {
            Heard::Typed(Typed(text)) => make(text),
            Heard::Enter | Heard::Escape => make(words.clone()),
        },
    )
}
