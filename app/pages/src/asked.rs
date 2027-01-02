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

/// The line a press is sealed into. Once it has a name, only that name says which turn or refusal is the press's: the
/// same words may stand twice.
#[derive(Debug, Clone)]
enum Sealed {
    /// The seal has not answered, so the box has not been handed the line.
    Sealing,
    /// The tab could not spell it yet, so only its words say which it is.
    Unnamed,
    Named(String),
}

#[derive(Debug, Clone)]
pub(crate) struct Press {
    pub(crate) name: Question,
    pub(crate) words: String,
    /// How many turns the conversation had at the press, so its turn is none of those. `None` where no window said.
    since: Option<usize>,
    line: Sealed,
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
            line: Sealed::Sealing,
            found: Found::Pending,
        };
        if let Some((at, held)) = refused.and_then(|at| self.0.get_mut(at).map(|p| (at, p))) {
            *held = press;
            at
        } else {
            self.0.push(press);
            self.0.len() - 1
        }
    }

    pub(crate) fn sealed_into(&mut self, at: usize, line: Option<String>) {
        if let Some(press) = self.0.get_mut(at) {
            press.line = line.map_or(Sealed::Unnamed, Sealed::Named);
        }
    }

    /// The tab could not seal the press. One sent again stands refused as it did.
    pub(crate) fn failed(&mut self, at: usize, again: Option<&str>) {
        if let Some(press) = self.0.get_mut(at) {
            press.found = again.map_or(Found::Failed, |line| Found::Refused(line.to_owned()));
        }
    }

    /// Finds each pending press in the window: its refusal, or the first turn of a person's that no press has, after
    /// those there were. Answers where each one found now stands.
    pub(crate) fn find(
        &mut self,
        p: &ConversationPayload,
        retried: &BTreeSet<String>,
        undrawn: &BTreeSet<usize>,
    ) -> Vec<Found> {
        // The box refuses a line whose turn stood while it was on its way: that turn is another's from then on.
        let ruled: BTreeSet<&str> = p
            .waiting
            .iter()
            .filter_map(refused::asked)
            .map(|(line, ..)| line)
            .filter(|line| !retried.contains(*line))
            .collect();
        for press in &mut self.0 {
            if let (Found::Turn(_), Sealed::Named(line)) = (&press.found, &press.line)
                && ruled.contains(line.as_str())
            {
                press.found = Found::Refused(line.clone());
            }
        }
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
            let mut persons = p
                .turns
                .iter()
                .enumerate()
                .filter(|(_, t)| matches!(t.who, Speaker::Person { .. }))
                .filter(|(_, t)| !taken.contains(&t.index));
            let of_it = |(at, t): &(usize, &TurnRow)| match &press.line {
                Sealed::Named(line) => p.lines.get(*at) == Some(line),
                Sealed::Sealing | Sealed::Unnamed => t.text == press.words,
            };
            let turn = match (press.since, &press.line) {
                (Some(since), _) => persons.filter(|(_, t)| t.index >= since).find(of_it),
                // Any of these words may be an older turn: only the seal's answer can tell.
                (None, Sealed::Sealing) => None,
                (None, Sealed::Unnamed | Sealed::Named(_)) => persons.rfind(of_it),
            };
            if let Some((_, t)) = turn {
                taken.insert(t.index);
                // Its bubble stands until the turn does: one step retires the one and draws the other.
                if !undrawn.contains(&t.index) {
                    press.found = Found::Turn(t.index);
                    found.push(press.found.clone());
                }
                continue;
            }
            let ruled = p
                .waiting
                .iter()
                .filter_map(refused::asked)
                .find(|(line, _, sent)| {
                    !retried.contains(*line)
                        && !refused.contains(*line)
                        && match &press.line {
                            Sealed::Sealing => false,
                            Sealed::Unnamed => sent.text == press.words,
                            Sealed::Named(of) => of == line,
                        }
                });
            if let Some((line, ..)) = ruled {
                press.found = Found::Refused(line.to_owned());
                refused.insert(line.to_owned());
                found.push(press.found.clone());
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::{Value, json};

    use super::{ConversationPayload, Found, Presses};

    fn window(turns: &[Value], waiting: &Value) -> ConversationPayload {
        serde_json::from_value(
            json!({"id": "c", "title": "", "model": "", "opened": "", "turns": turns,
            "lines": vec!["a"; turns.len()], "proposals": [], "unplaced": [], "waiting": waiting,
            "state": "idle", "first": 0, "total": turns.len(), "again": null, "rounds": []}),
        )
        .unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn a_press_takes_no_older_turn_or_refusal_of_the_same_words() {
        let turn = json!({"index": 0, "text": "why", "at": "2026-09-15T09:00:00", "attempt": "current",
            "gone": null, "who": "person", "references": [], "attachments": [], "queued": true});
        let refused = json!([{"line": "old", "ruling": {"type": "Refused", "why": "no",
            "words": {"type": "Question", "text": "why", "references": [], "files": [], "attachments": []}}}]);
        let none = BTreeSet::new();
        let mut presses = Presses::default();
        let at = presses.press("why", None, None);
        assert_eq!(
            presses.find(&window(&[], &refused), &none, &BTreeSet::new()),
            vec![]
        );
        let while_sealing = window(std::slice::from_ref(&turn), &json!([]));
        assert_eq!(
            presses.find(&while_sealing, &none, &BTreeSet::new()),
            vec![]
        );
        presses.sealed_into(at, Some("new".to_owned()));
        let older = window(std::slice::from_ref(&turn), &refused);
        assert_eq!(presses.find(&older, &none, &BTreeSet::new()), vec![]);
    }

    #[test]
    fn a_press_whose_turn_the_box_then_refuses_is_refused_and_sent_again_finds_its_new_turn() {
        let turn = json!({"index": 0, "text": "why", "at": "2026-09-15T09:00:00", "attempt": "current",
            "gone": null, "who": "person", "references": [], "attachments": [], "queued": true});
        let refused = json!([{"line": "a", "ruling": {"type": "Refused", "why": "no",
            "words": {"type": "Question", "text": "why", "references": [], "files": [], "attachments": []}}}]);
        let none = BTreeSet::new();
        let mut presses = Presses::default();
        let at = presses.press("why", Some(0), None);
        presses.sealed_into(at, Some("a".to_owned()));
        presses.find(
            &window(std::slice::from_ref(&turn), &json!([])),
            &none,
            &BTreeSet::new(),
        );
        presses.find(&window(&[], &refused), &none, &BTreeSet::new());
        let found = |presses: &Presses| presses.iter().map(|p| p.found.clone()).collect::<Vec<_>>();
        assert_eq!(found(&presses), vec![Found::Refused("a".to_owned())]);
        assert_eq!(presses.press("why", Some(0), Some("a")), at);
        presses.find(
            &window(&[turn], &json!([])),
            &BTreeSet::from(["a".to_owned()]),
            &BTreeSet::new(),
        );
        assert_eq!(found(&presses), vec![Found::Turn(0)]);
    }
}
