use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What one todo does for its goals.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, FromJson, TS)]
pub struct Work {
    /// The owner's last day to do it, `YYYY-MM-DD`.
    pub due: Option<String>,
    pub goals: Vec<Does>,
}

/// The levels of one goal. A level is absent where the goal does not count.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromJson, TS)]
pub struct Does {
    pub goal: String,
    pub now: Option<f64>,
    pub done: Option<f64>,
    /// The level once the deadline of the todo has passed, or where nobody cares for a todo that
    /// recurs. Absent where neither can still happen.
    pub missed: Option<f64>,
}

impl Does {
    /// The pair as a person reads it: `60 → 70%`, and one number for a pair that rounds to one.
    #[must_use]
    pub fn pair(&self) -> String {
        match (self.now.map(whole), self.done.map(whole)) {
            (Some(now), Some(done)) if now != done => format!("{now} → {done}%"),
            (_, Some(level)) | (Some(level), None) => format!("{level}%"),
            (None, None) => "no level".to_owned(),
        }
    }

    /// The levels as a person reads them: `60 → 70%, 40% if missed`.
    #[must_use]
    pub fn words(&self) -> String {
        let pair = self.pair();
        match self.missed {
            Some(missed) => format!("{pair}, {}% if missed", whole(missed)),
            None => pair,
        }
    }
}

fn whole(level: f64) -> String {
    format!("{:.0}", level * 100.0)
}

impl Work {
    /// One line for the deadline and one for each goal.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let due = self.due.iter().map(|due| format!("due {due}"));
        let goals = self
            .goals
            .iter()
            .map(|does| format!("{}: {}", does.goal, does.words()));
        due.chain(goals).collect()
    }
}
