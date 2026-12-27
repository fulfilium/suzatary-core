//! The answer to a todo past its deadline: it was done on some day, it was not done, or it has a
//! new date. One tap cannot say which, so each asks.

use crate::chrome::para;
use chrono::NaiveDate;
use components::{Go, button};
use suzatary_api::wire::{Edited, Timing};
use viewtree::Attr::{AriaLabel, Data, Role};
use viewtree::{Node, view};

use super::{Fx, Model, Msg};
use crate::actions::Past;
use crate::chrome::percent;
use crate::form::{self, Refusal};
use crate::forms::{Draft, SAVING};
use crate::runtime::{Act, TodoWrite, When, act, alert};
use crate::todoparts::{Acting, Verb};
use crate::zone::noon;

/// The question under a past row.
#[derive(Debug, Clone)]
pub(crate) struct Late {
    todo: String,
    what: Closing,
    day: String,
    said: Refusal,
}

impl Draft for Late {
    fn todo(&self) -> &str {
        &self.todo
    }

    fn refuse(&mut self, words: &str) {
        self.said.say(words);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Closing {
    /// The day it was done.
    Done,
    NewDate,
}

#[derive(Debug, Clone)]
pub enum LateMsg {
    /// A second press on the same button shuts the question.
    Ask {
        todo: String,
        what: Closing,
        day: String,
    },
    Day(String),
    Save,
}

const NO_DAY: &str = "Give the day.";
const NOT_YET: &str = "That day has not come yet.";
const ALREADY_PAST: &str = "The new date must be today or later.";

/// The day `what` can take, or why not.
fn read(what: Closing, day: &str, today: NaiveDate) -> Result<NaiveDate, &'static str> {
    let day = day.parse::<NaiveDate>().map_err(|_| NO_DAY)?;
    match what {
        Closing::Done if day > today => Err(NOT_YET),
        Closing::NewDate if day < today => Err(ALREADY_PAST),
        Closing::Done | Closing::NewDate => Ok(day),
    }
}

impl Model {
    pub(super) fn late(&mut self, msg: LateMsg) -> Vec<Fx> {
        match (msg, self.late.opened_mut()) {
            (LateMsg::Ask { todo, what, .. }, Some(open))
                if open.todo == todo && open.what == what =>
            {
                self.late.forget();
            }
            (LateMsg::Ask { todo, what, day }, _) => self.late.open(&todo, |typed| {
                typed
                    .filter(|late| late.what == what)
                    .unwrap_or_else(|| Late {
                        todo: todo.clone(),
                        what,
                        day,
                        said: Refusal::default(),
                    })
            }),
            (LateMsg::Day(words), Some(late)) => {
                late.said.edited();
                late.day = words;
            }
            (LateMsg::Save, Some(_)) => return self.late_saved(),
            (LateMsg::Day(_) | LateMsg::Save, None) => {}
        }
        Vec::new()
    }

    fn late_saved(&mut self) -> Vec<Fx> {
        let today = self.today();
        let Some(late) = self.late.opened_mut() else {
            return Vec::new();
        };
        let day = match read(late.what, &late.day, today) {
            Ok(day) => day,
            Err(why) => {
                late.said.say(why);
                return vec![alert(why.to_owned())];
            }
        };
        let (todo, what) = (late.todo.clone(), late.what);
        match what {
            Closing::Done => {
                let when = if day == today {
                    When::Now
                } else {
                    When::At {
                        at: noon(&self.context.offsets, day),
                    }
                };
                self.act_at(&todo, Acting::Verb(Verb::Done), when)
            }
            Closing::NewDate => {
                self.late.send();
                vec![act(
                    super::Ask::NewDate(todo.clone()),
                    Act::Write {
                        chain: self.chain.clone(),
                        when: When::Now,
                        hold_ms: 0,
                        write: TodoWrite::Edit {
                            edited: Box::new(Edited {
                                todo,
                                body: None,
                                detail: None,
                                waiting_on: None,
                                timing: Some(Timing::Due { day }),
                                goals: Vec::new(),
                                groups: Vec::new(),
                            }),
                        },
                    },
                )]
            }
        }
    }

    /// The three answers under a past row, and the question of the one that is open.
    pub(super) fn late_view(&self, past: &Past<'_>) -> Vec<Node<Msg>> {
        let id = &past.entry.todo;
        if self.late.is_sent(id) {
            return vec![para("meta", SAVING)];
        }
        let asks = |what: Closing, day: String| {
            Msg::Late(LateMsg::Ask {
                todo: id.clone(),
                what,
                day,
            })
        };
        let today = self.today();
        let open = self.late.open_on(id);
        let pressed = match open.map(|late| late.what) {
            Some(Closing::Done) => "done",
            Some(Closing::NewDate) => "date",
            None => "",
        };
        let answers = view! { Div "lateanswers" {Role => "group", AriaLabel => "What happened", Data("asked") => pressed} [
            button("Done", Go::Act(asks(Closing::Done, past.due.to_owned()))),
            button("Not done", Go::Act(Msg::Act(id.clone(), Verb::Cancel))),
            button("New date", Go::Act(asks(Closing::NewDate, String::new()))),
        ] };
        let question = open.map(|late| {
            let (label, days) = match late.what {
                Closing::Done => ("Done on", form::until(today)),
                Closing::NewDate => ("New date", form::since(today)),
            };
            view! { Div "latequestion" [
                view! { Div "lateday" [
                    form::day(&format!("late-{id}"), label, days, &late.day, &late.said, |t| Msg::Late(LateMsg::Day(t))),
                    button("Save", Go::Act(Msg::Late(LateMsg::Save))),
                ] },
                self.levels_on(late.what, &late.day, past),
            ] }
        });
        std::iter::once(answers).chain(question).collect()
    }

    /// Where each goal stands if the todo was done on `day`.
    fn levels_on(&self, what: Closing, day: &str, past: &Past<'_>) -> Vec<Node<Msg>> {
        let Ok(day) = read(what, day, self.today()) else {
            return Vec::new();
        };
        match what {
            Closing::NewDate => Vec::new(),
            Closing::Done => past
                .works
                .iter()
                .flat_map(|work| work.goals.iter().map(move |does| (work, does)))
                .filter_map(|(work, does)| {
                    let late = work.due.as_deref().is_some_and(|due| day.to_string().as_str() > due);
                    let name = self.name_of(&does.goal);
                    Some(if late {
                        view! { P "latelevel" [format!("{name}: {}, it was late", percent(does.now?))] }
                    } else {
                        view! { P "latelevel" [format!("{name}: {}", percent(does.done?))] }
                    })
                })
                .collect(),
        }
    }
}
