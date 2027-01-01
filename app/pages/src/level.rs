//! The form that sets the level of a goal: a percent and the reason for it.

use crate::chrome::para;
use components::{Disclosure, Fold, Go, button};
use viewtree::{Node, view};

use crate::form::{self, Refusal};
use crate::forms::{Draft, Forms, SAVING};
use crate::runtime::{Act, Effect, TodoWrite, When, act, alert};
use suzatary_api::wire::Levelled;
use suzatary_todo::wire::todo::{Entry, Fulfillment};

const WHY: &str = "Say why the level is that.";

#[derive(Debug, Clone)]
pub(crate) struct Level {
    goal: String,
    percent: String,
    why: String,
    said: Refusal,
}

pub(crate) type Levelling = Forms<Level>;

impl Draft for Level {
    fn todo(&self) -> &str {
        &self.goal
    }

    fn refuse(&mut self, words: &str) {
        self.said.say(words);
    }
}

#[derive(Debug, Clone)]
pub enum LevelMsg {
    Open { goal: String, now: String },
    Shut,
    Percent(String),
    Why(String),
    Send,
    Escape,
}

/// The level of a goal as the form starts from it.
pub(crate) fn now_of(goal: &Entry) -> String {
    goal.value
        .and_then(Fulfillment::number)
        .map_or_else(String::new, form::as_percent)
}

impl Level {
    fn read(&self) -> Result<Levelled, &'static str> {
        let percent = form::percent(&self.percent)?;
        let why = self.why.trim();
        if why.is_empty() {
            return Err(WHY);
        }
        Ok(Levelled {
            situation: self.goal.clone(),
            percent,
            why: why.to_owned(),
        })
    }

    fn view(&self) -> Node<LevelMsg> {
        view! { Div "draftform" [
            view! { Div "draftrow" [
                form::compact("level-percent", "Level, a whole percent", "level, 0 to 100", &self.percent, LevelMsg::Percent, Some(LevelMsg::Send), Some(LevelMsg::Escape)),
                form::compact("level-why", "Why this level", "why this level", &self.why, LevelMsg::Why, Some(LevelMsg::Send), Some(LevelMsg::Escape)),
                button("Set level", Go::Act(LevelMsg::Send)),
            ] },
            self.said.view(),
        ] }
    }
}

impl Forms<Level> {
    /// `ask` names the goal that the act is about.
    pub(crate) fn update<A>(
        &mut self,
        chain: &str,
        msg: LevelMsg,
        ask: impl FnOnce(String) -> A,
    ) -> Vec<Effect<A>> {
        match (msg, self.opened_mut()) {
            (LevelMsg::Open { goal, now }, _) => self.open(&goal, |typed| {
                typed.unwrap_or_else(|| Level {
                    goal: goal.clone(),
                    percent: now,
                    why: String::new(),
                    said: Refusal::default(),
                })
            }),
            (LevelMsg::Shut, _) => self.forget(),
            (LevelMsg::Percent(words), Some(level)) => {
                level.said.edited();
                level.percent = words;
            }
            (LevelMsg::Why(words), Some(level)) => {
                level.said.edited();
                level.why = words;
            }
            (LevelMsg::Send, Some(level)) => match level.read() {
                Err(words) => {
                    level.said.say(words);
                    return vec![alert(words.to_owned())];
                }
                Ok(levelled) => {
                    level.said.edited();
                    self.send();
                    let goal = levelled.situation.clone();
                    return vec![act(
                        ask(goal),
                        Act::Write {
                            chain: chain.to_owned(),
                            when: When::Now,
                            hold_ms: 0,
                            write: TodoWrite::Level {
                                level: Box::new(levelled),
                            },
                        },
                    )];
                }
            },
            (LevelMsg::Percent(_) | LevelMsg::Why(_) | LevelMsg::Send, None)
            | (LevelMsg::Escape, _) => {}
        }
        Vec::new()
    }

    /// The line of `goal`, and the form below it where it is open.
    pub(crate) fn view(&self, goal: &str, now: String) -> Node<LevelMsg> {
        if self.is_sent(goal) {
            return para("meta", SAVING);
        }
        let open = self.open_on(goal);
        let flip = match open {
            Some(_) => LevelMsg::Shut,
            None => LevelMsg::Open {
                goal: goal.to_owned(),
                now,
            },
        };
        Disclosure::new(
            "Set the level",
            Fold::of_open(open.is_some()),
            format!("levelbody-{goal}"),
        )
        .drawn("setlevel", flip, || {
            open.map(Level::view).into_iter().collect()
        })
    }
}
