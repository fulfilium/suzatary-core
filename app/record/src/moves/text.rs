//! The text a person or a model writes a todo's moves in, parsed once into the edit types.
//!
//! `+goal=0.7` states the level of the goal once the todo is done, `+goal=0.5..0.7` also its level
//! now, and `+goal=0.7/0.4` also its level if the todo misses its deadline. A level that is left out,
//! as in `+goal=0.5..` or `+goal=/0.4`, stays as it is. `-goal` drops the link. Terms are
//! comma-separated.

use std::fmt;

use prodrome_data::event::TodoId;
use prodrome_data::level::Level;
use prodrome_reading::work::Link;

use super::{Due, MoveEdit};

/// The comma-separated terms of `--moves`, or of a card's `moves`.
pub fn edits(text: &str) -> Result<Vec<MoveEdit>, String> {
    if text.is_empty() {
        return Ok(Vec::new());
    }
    text.split(',').map(move_edit).collect()
}

/// One term.
pub fn move_edit(text: &str) -> Result<MoveEdit, String> {
    let fail = |why: String| format!("{text:?}: {why}");
    if let Some(goal) = text.strip_prefix('-') {
        return goal_id(goal).map(MoveEdit::Drop).map_err(fail);
    }
    let Some(link) = text.strip_prefix('+') else {
        return Err(fail(
            "start it with + to state what the todo does for a goal, or - to drop a link"
                .to_owned(),
        ));
    };
    let Some((goal, levels)) = link.split_once('=') else {
        return Err(fail(format!(
            "write the level of the goal once the todo is done, as +{link}=0.7, with its level now \
             as +{link}=0.5..0.7, and with a deadline its level if missed, as +{link}=0.7/0.4"
        )));
    };
    let goal = goal_id(goal).map_err(fail)?;
    let (levels, missed) = match levels.split_once('/') {
        Some((levels, missed)) => (levels, Some(missed)),
        None => (levels, None),
    };
    let (now, done) = match levels.split_once("..") {
        Some((now, done)) => (Some(now), said(done)),
        None => (None, said(levels)),
    };
    let level = |text: Option<&str>| text.map(level).transpose().map_err(fail);
    let (now, done, missed) = (level(now)?, level(done)?, level(missed)?);
    if (now, done, missed) == (None, None, None) {
        return Err(fail(format!("say a level of {goal}, as +{goal}=0.7")));
    }
    Ok(MoveEdit::Set(Link {
        goal,
        now,
        done,
        missed,
    }))
}

fn said(text: &str) -> Option<&str> {
    Some(text).filter(|text| !text.is_empty())
}

/// `--due`: a day, or `none`.
pub fn due(text: &str) -> Result<Due, String> {
    if text == "none" {
        return Ok(Due::Never);
    }
    suzatary_base::day::parse_day(text)
        .map(Due::Day)
        .map_err(|failed| format!("{text:?}: {failed}, or none"))
}

impl fmt::Display for MoveEdit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MoveEdit::Set(Link {
                goal,
                now,
                done,
                missed,
            }) => {
                write!(f, "+{goal}=")?;
                now.map_or(Ok(()), |now| write!(f, "{}..", now.get()))?;
                done.map_or(Ok(()), |done| write!(f, "{}", done.get()))?;
                missed.map_or(Ok(()), |missed| write!(f, "/{}", missed.get()))
            }
            MoveEdit::Drop(goal) => write!(f, "-{goal}"),
        }
    }
}

impl fmt::Display for Due {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Due::Day(day) => write!(f, "{day}"),
            Due::Never => f.write_str("none"),
        }
    }
}

fn level(text: &str) -> Result<Level, String> {
    let refused = || format!("a level is a number from 0 to 1, where low is urgent, got {text:?}");
    let number = text.parse().map_err(|_| refused())?;
    Level::new(number).map_err(|_| refused())
}

fn goal_id(text: &str) -> Result<TodoId, String> {
    TodoId::new(text).map_err(|e| e.to_string())
}
