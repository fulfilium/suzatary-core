//! The questions this page sent, each under the one name it keeps from the press on: while no window holds it, as a
//! turn, and refused.

use std::collections::BTreeSet;

use suzatary_topics::wire::topics::{ConversationPayload, Speaker, TurnRow};

use crate::refused;

/// Which question a message is of. Asked and answered, it keeps this name.
///
/// A line's name cannot be it: the line is sealed after the press, in the worker, and a window holds the question's
/// turn no sooner. So the press is the name, and the line, once the seal answers with it, only says which turn or
/// refusal is this question's.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Question {
    /// The nth press on this page.
    Pressed(usize),
    /// A round this page did not see asked, by the turn that opened it.
    Round(usize),
    /// A refused line this page did not see asked.
    Line(String),
    /// Being answered before any window holds it.
    Unheard,
}

impl Question {
    pub(crate) fn name(&self) -> String {
        match self {
            Question::Pressed(n) => format!("pressed-{n}"),
            Question::Round(turn) => turn.to_string(),
            Question::Line(line) => format!("line-{line}"),
            Question::Unheard => "unheard".to_owned(),
        }
    }
}

/// Where a press stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Found {
    /// No window holds it.
    Pending,
    /// The turn that holds it.
    Turn(usize),
    /// The box refused its line.
    Refused(String),
    /// The tab could not seal it.
    Failed,
}

#[derive(Debug, Clone)]
pub(crate) struct Press {
    pub(crate) name: Question,
    pub(crate) words: String,
    /// How many turns the conversation had at the press, so its turn is none of those. `None` where no window said.
    since: Option<usize>,
    /// The line it was sealed into.
    line: Option<String>,
    pub(crate) found: Found,
}

/// Every press of this page, in order. A press is named by its place here, so none is ever taken out.
#[derive(Debug, Clone, Default)]
pub(crate) struct Presses(Vec<Press>);

impl Presses {
    /// A press of `words`. One sent again from its refusal keeps the name it had.
    pub(crate) fn press(
        &mut self,
        words: &str,
        since: Option<usize>,
        again: Option<&str>,
    ) -> usize {
        let refused = again.and_then(|line| {
            self.0
                .iter()
                .position(|p| matches!(&p.found, Found::Refused(of) if of == line))
        });
        let name = match (refused, again) {
            (Some(at), _) => self.0.get(at).map(|p| p.name.clone()),
            (None, Some(line)) => Some(Question::Line(line.to_owned())),
            (None, None) => None,
        };
        let press = Press {
            name: name.unwrap_or(Question::Pressed(self.0.len())),
            words: words.to_owned(),
            since,
            line: None,
            found: Found::Pending,
        };
        match refused.and_then(|at| self.0.get_mut(at).map(|p| (at, p))) {
            Some((at, held)) => {
                *held = press;
                at
            }
            None => {
                self.0.push(press);
                self.0.len() - 1
            }
        }
    }

    pub(crate) fn sealed_into(&mut self, at: usize, line: Option<String>) {
        if let Some(press) = self.0.get_mut(at) {
            press.line = line;
        }
    }

    /// The tab could not seal the press. One sent again stands refused as it did.
    pub(crate) fn failed(&mut self, at: usize, again: Option<&str>) {
        if let Some(press) = self.0.get_mut(at) {
            press.found = again.map_or(Found::Failed, |line| Found::Refused(line.to_owned()));
        }
    }

    /// Finds each pending press in the window: its refusal, or the first turn of a person's that no press has, after
    /// those there were, of its line or else in its words. Answers the turns found.
    pub(crate) fn find(
        &mut self,
        p: &ConversationPayload,
        retried: &BTreeSet<String>,
    ) -> Vec<usize> {
        let mut taken: BTreeSet<usize> = self.0.iter().filter_map(Press::turn).collect();
        let mut refused: BTreeSet<String> = self
            .0
            .iter()
            .filter_map(|p| match &p.found {
                Found::Refused(line) => Some(line.clone()),
                Found::Pending | Found::Turn(_) | Found::Failed => None,
            })
            .collect();
        let mut found = Vec::new();
        for press in &mut self.0 {
            if press.found != Found::Pending {
                continue;
            }
            let persons = p
                .turns
                .iter()
                .enumerate()
                .filter(|(_, t)| matches!(t.who, Speaker::Person { .. }))
                .filter(|(_, t)| !taken.contains(&t.index));
            let of_it = |(at, t): &(usize, &TurnRow)| {
                (press.line.is_some() && p.lines.get(*at) == press.line.as_ref())
                    || t.text == press.words
            };
            let turn = match press.since {
                Some(since) => persons.filter(|(_, t)| t.index >= since).find(of_it),
                None => persons.filter(of_it).last(),
            };
            if let Some((_, t)) = turn {
                press.found = Found::Turn(t.index);
                taken.insert(t.index);
                found.push(t.index);
                continue;
            }
            let ruled = p
                .waiting
                .iter()
                .filter_map(refused::asked)
                .find(|(line, _, sent)| {
                    !retried.contains(*line)
                        && !refused.contains(*line)
                        && (press.line.as_deref() == Some(*line) || sent.text == press.words)
                });
            if let Some((line, ..)) = ruled {
                press.found = Found::Refused(line.to_owned());
                refused.insert(line.to_owned());
            }
        }
        found
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &Press> {
        self.0.iter()
    }

    /// The name of the question turn `turn` holds.
    pub(crate) fn of_turn(&self, turn: usize) -> Question {
        self.0
            .iter()
            .find(|p| p.turn() == Some(turn))
            .map_or(Question::Round(turn), |p| p.name.clone())
    }

    /// The line the box refused `question` as, the latest where it was sent again.
    pub(crate) fn refused_line(&self, question: &Question) -> Option<String> {
        match (self.0.iter().find(|p| p.name == *question), question) {
            (Some(press), _) => match &press.found {
                Found::Refused(line) => Some(line.clone()),
                Found::Pending | Found::Turn(_) | Found::Failed => None,
            },
            (None, Question::Line(line)) => Some(line.clone()),
            (None, Question::Pressed(_) | Question::Round(_) | Question::Unheard) => None,
        }
    }

    /// The name of the question the box refused as `line`.
    pub(crate) fn of_refused(&self, line: &str) -> Question {
        self.0
            .iter()
            .find(|p| matches!(&p.found, Found::Refused(of) if of == line))
            .map_or_else(|| Question::Line(line.to_owned()), |p| p.name.clone())
    }
}

impl Press {
    pub(crate) fn turn(&self) -> Option<usize> {
        match self.found {
            Found::Turn(turn) => Some(turn),
            Found::Pending | Found::Refused(_) | Found::Failed => None,
        }
    }
}
