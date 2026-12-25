//! The form that sets the level of a goal: a percent and the reason for it.

use components::{Disclosure, Fold, Go, button};
use viewtree::Node;
use viewtree::view;

use crate::form::{self, Refusal};
use crate::runtime::Act;
use suzatary_api::wire::Levelled;
use suzatary_todo::wire::todo::{Entry, Fulfillment};

const WHY: &str = "Say why the level is that.";

/// The form of at most one goal at a time.
#[derive(Debug, Clone, Default)]
pub(crate) enum Levelling {
    #[default]
    Shut,
    Open {
        goal: String,
        percent: String,
        why: String,
        said: Refusal,
    },
}

#[derive(Debug, Clone)]
pub enum LevelMsg {
    Open { goal: String, now: String },
    Shut,
    Percent(String),
    Why(String),
    Send,
}

/// What an edit of the form asks of its page.
pub(crate) enum Asks {
    Nothing,
    /// Say these words to a screen reader; the form shows them.
    Say(&'static str),
    Act(Act),
}

/// The level of a goal as the form starts from it.
pub(crate) fn now_of(goal: &Entry) -> String {
    goal.value
        .and_then(Fulfillment::number)
        .map_or_else(String::new, form::as_percent)
}

impl Levelling {
    pub(crate) fn update(&mut self, chain: &str, msg: LevelMsg) -> Asks {
        match (msg, &mut *self) {
            (LevelMsg::Open { goal, now }, _) => {
                *self = Levelling::Open {
                    goal,
                    percent: now,
                    why: String::new(),
                    said: Refusal::default(),
                };
                Asks::Nothing
            }
            (LevelMsg::Shut, _) => {
                *self = Levelling::Shut;
                Asks::Nothing
            }
            (LevelMsg::Percent(words), Levelling::Open { percent, said, .. }) => {
                said.edited();
                *percent = words;
                Asks::Nothing
            }
            (LevelMsg::Why(words), Levelling::Open { why, said, .. }) => {
                said.edited();
                *why = words;
                Asks::Nothing
            }
            (
                LevelMsg::Send,
                Levelling::Open {
                    goal,
                    percent,
                    why,
                    said,
                },
            ) => {
                let why = why.trim();
                let read = form::percent(percent);
                match read.and_then(|percent| {
                    if why.is_empty() {
                        Err(WHY)
                    } else {
                        Ok(percent)
                    }
                }) {
                    Err(words) => {
                        said.say(words);
                        Asks::Say(words)
                    }
                    Ok(percent) => {
                        said.edited();
                        Asks::Act(Act::Level {
                            chain: chain.to_owned(),
                            level: Box::new(Levelled {
                                situation: goal.clone(),
                                percent,
                                why: why.to_owned(),
                            }),
                        })
                    }
                }
            }
            (LevelMsg::Percent(_) | LevelMsg::Why(_) | LevelMsg::Send, Levelling::Shut) => {
                Asks::Nothing
            }
        }
    }

    /// The box refused the level.
    pub(crate) fn refused(&mut self, words: &str) {
        if let Levelling::Open { said, .. } = self {
            said.say(words);
        }
    }

    /// The line of `goal`, and the form below it where it is open.
    pub(crate) fn view(&self, goal: &str, now: String) -> Node<LevelMsg> {
        let open = match self {
            Levelling::Open {
                goal: open,
                percent,
                why,
                said,
            } if open == goal => Some((percent, why, said)),
            Levelling::Open { .. } | Levelling::Shut => None,
        };
        let flip = match open {
            Some(_) => LevelMsg::Shut,
            None => LevelMsg::Open {
                goal: goal.to_owned(),
                now,
            },
        };
        Disclosure::new("Set the level", Fold::of_open(open.is_some()), format!("levelbody-{goal}")).drawn("setlevel", flip, || {
            open.into_iter()
                .map(|(percent, why, said)| {
                    view! { Div "draftform" [
                        view! { Div "draftrow" [
                            form::compact("level-percent", "Level, a whole percent", "level, 0 to 100", percent, LevelMsg::Percent, Some(LevelMsg::Send)),
                            form::compact("level-why", "Why this level", "why this level", why, LevelMsg::Why, Some(LevelMsg::Send)),
                            button("Set level", Go::Act(LevelMsg::Send)),
                        ] },
                        said.view(),
                    ] }
                })
                .collect()
        })
    }
}
