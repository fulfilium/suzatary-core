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
    /// The level that the todo sets for the goal if it misses its deadline.
    pub missed: Option<f64>,
    /// The level that the goal reaches just after the deadline if nothing is done. Absent where no
    /// deadline is ahead.
    pub left: Option<f64>,
}

impl Does {
    /// The level now and with the todo done: `60 → 70%`, or one number where they round to one.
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
        match self.left {
            Some(left) => format!("{pair}, {}% if missed", whole(left)),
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
