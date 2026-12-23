//! The answer to a todo past its deadline: it was done on some day, it was not done, or it has a
//! new date. One tap cannot say which, so each asks.

use chrono::NaiveDate;
use components::{Go, button};
use suzatary_api::wire::{Edited, Timing};
use viewtree::Attr::{AriaLabel, Data, Role};
use viewtree::{Node, view};

use super::{Fx, Model, Msg};
use crate::actions::Past;
use crate::chrome::percent;
use crate::form::{self, Refusal};
use crate::runtime::{self, Act, AppEffect, Effect, When, alert};
use crate::todoparts::{Acting, Verb};
use crate::zone::noon;

/// The question that is open under a past row, of at most one row at a time.
#[derive(Debug, Clone, Default)]
pub(crate) enum Late {
    #[default]
    Shut,
    Asks {
        todo: String,
        what: Closing,
        day: String,
        said: Refusal,
    },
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
        match (msg, &mut self.late) {
            (
                LateMsg::Ask { todo, what, .. },
                Late::Asks {
                    todo: open,
                    what: asked,
                    ..
                },
            ) if *open == todo && *asked == what => {
                self.late = Late::Shut;
                Vec::new()
            }
            (LateMsg::Ask { todo, what, day }, _) => {
                self.late = Late::Asks {
                    todo,
                    what,
                    day,
                    said: Refusal::default(),
                };
                Vec::new()
            }
            (LateMsg::Day(words), Late::Asks { day, said, .. }) => {
                said.edited();
                *day = words;
                Vec::new()
            }
            (LateMsg::Save, Late::Asks { .. }) => self.late_saved(),
            (LateMsg::Day(_) | LateMsg::Save, Late::Shut) => Vec::new(),
        }
    }

    fn late_saved(&mut self) -> Vec<Fx> {
        let today = self.today();
        let Late::Asks {
            todo,
            what,
            day,
            said,
        } = &mut self.late
        else {
            return Vec::new();
        };
        let day = match read(*what, day, today) {
            Ok(day) => day,
            Err(why) => {
                said.say(why);
                return vec![alert(why.to_owned())];
            }
        };
        let (todo, what) = (todo.clone(), *what);
        match what {
            Closing::Done => {
                self.late = Late::Shut;
                let when = if day == today {
                    When::Now
                } else {
                    When::At {
                        at: noon(&self.context.offsets, day),
                    }
                };
                self.act_at(&todo, Acting::Verb(Verb::Done), when)
            }
            Closing::NewDate => vec![Effect::Other(AppEffect::Act {
                ask: super::Ask::NewDate,
                act: Act::Edit {
                    chain: self.chain.clone(),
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
                secret: runtime::Secret::None,
            })],
        }
    }

    /// The box's answer to a new date.
    pub(super) fn redated(&mut self, answer: Result<(), String>) -> Vec<Fx> {
        match answer {
            Ok(()) => {
                self.late = Late::Shut;
                Vec::new()
            }
            Err(words) => {
                if let Late::Asks { said, .. } = &mut self.late {
                    said.say(&words);
                }
                vec![alert(words)]
            }
        }
    }

    /// The three answers under a past row, and the question of the one that is open.
    pub(super) fn late_view(&self, past: &Past<'_>) -> Vec<Node<Msg>> {
        let id = &past.entry.todo;
        let asks = |what: Closing, day: String| {
            Msg::Late(LateMsg::Ask {
                todo: id.clone(),
                what,
                day,
            })
        };
        let today = self.today();
        let open = match &self.late {
            Late::Asks {
                todo,
                what,
                day,
                said,
            } if todo == id => Some((*what, day, said)),
            Late::Asks { .. } | Late::Shut => None,
        };
        let pressed = match open {
            Some((Closing::Done, ..)) => "done",
            Some((Closing::NewDate, ..)) => "date",
            None => "",
        };
        let answers = view! { Div "lateanswers" {Role => "group", AriaLabel => "What happened", Data("asked") => pressed} [
            button("Done", Go::Act(asks(Closing::Done, past.due.to_owned()))),
            button("Not done", Go::Act(Msg::Act(id.clone(), Verb::Cancel))),
            button("New date", Go::Act(asks(Closing::NewDate, String::new()))),
        ] };
        let question = open.map(|(what, day, said)| {
            let (label, least, most) = match what {
                Closing::Done => ("Done on", None, Some(today)),
                Closing::NewDate => ("New date", Some(today), None),
            };
            view! { Div "latequestion" [
                view! { Div "lateday" [
                    form::day(&format!("late-{id}"), label, (least, most), day, said, |t| Msg::Late(LateMsg::Day(t)), Msg::Late(LateMsg::Save)),
                    button("Save", Go::Act(Msg::Late(LateMsg::Save))),
                ] },
                self.levels_on(what, day, past),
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
                        view! { P "latelevel" [format!("{name}: {}, it was late", percent(does.missed?))] }
                    } else {
                        view! { P "latelevel" [format!("{name}: {}", percent(does.done?))] }
                    })
                })
                .collect(),
        }
    }
}
