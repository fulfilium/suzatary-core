use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::held::Unsent;
use crate::onscreen::Wake;

/// How long an act may be on its way before the shell says so.
const LATE_MS: i64 = 5000;

/// What an act held for the connection says of its wait; the shell's toast and a question's turn
/// end on these words.
pub(crate) const GOES_WHEN_BACK: &str = "It goes through once the connection is back.";

/// When each act on its way was first seen, and what was last said about each todo.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "UnsentOutbox")]
pub(crate) struct Outbox {
    #[ts(type = "Record<string, number>")]
    since: BTreeMap<String, i64>,
    told: BTreeMap<String, Unsent>,
}

/// Whether a step says anything, and whether it is about one refused todo, which the line offers
/// to open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "OutboxSaid")]
enum Said {
    Quiet,
    Said { text: String, about: About },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "OutboxAbout")]
enum About {
    Refused { todo: String },
    Several,
}

/// The new state, what to say, and when to step again.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(rename = "OutboxStepped")]
pub(crate) struct Stepped {
    outbox: Outbox,
    said: Said,
    next: Wake,
    /// The acts on their way for `LATE_MS` or more: the ones the toast speaks of, and a question's
    /// turn reads the same set.
    late: Vec<String>,
}

fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        one.to_owned()
    } else {
        many.replace('#', &n.to_string())
    }
}

fn sentence(refused: usize, trust: usize, late: usize) -> String {
    let late_one = format!("A change is still on its way. {GOES_WHEN_BACK}");
    [
        (
            refused,
            "A change was refused. Open its todo to see why.",
            "# changes were refused. Open their todos to see why.",
        ),
        (
            trust,
            "A change waits for this device to be trusted, in Settings.",
            "# changes wait for this device to be trusted, in Settings.",
        ),
        (
            late,
            &late_one,
            "# changes are still on their way. They go through once the connection is back.",
        ),
    ]
    .into_iter()
    .filter(|(n, ..)| *n > 0)
    .map(|(n, one, many)| plural(n, one, many))
    .collect::<Vec<_>>()
    .join(" ")
}

/// What the shell hands in: the state, the unsent set and the clock.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(rename = "OutboxAsk")]
pub(crate) struct Asked {
    outbox: Outbox,
    unsent: BTreeMap<String, Unsent>,
    #[ts(type = "number")]
    now: i64,
}

pub(crate) fn step(
    Asked {
        outbox,
        unsent,
        now,
    }: Asked,
) -> Stepped {
    outbox.step(&unsent, now)
}

impl Outbox {
    /// Said once per todo and state: a state it was already told of says nothing, a todo that
    /// settled is forgotten.
    fn step(&self, unsent: &BTreeMap<String, Unsent>, now: i64) -> Stepped {
        let since: BTreeMap<String, i64> = unsent
            .iter()
            .filter(|(_, u)| **u == Unsent::Sending)
            .map(|(k, _)| (k.clone(), self.since.get(k).copied().unwrap_or(now)))
            .collect();
        let due: Vec<(&String, Unsent)> = unsent
            .iter()
            .filter(|(k, u)| {
                self.told.get(*k) != Some(*u)
                    && (**u != Unsent::Sending
                        || since.get(*k).is_some_and(|at| now - at >= LATE_MS))
            })
            .map(|(k, u)| (k, *u))
            .collect();
        let mut told: BTreeMap<String, Unsent> = self
            .told
            .iter()
            .filter(|(k, u)| unsent.get(*k) == Some(*u))
            .map(|(k, u)| (k.clone(), *u))
            .collect();
        told.extend(due.iter().map(|(k, u)| ((*k).clone(), *u)));
        let count = |which| due.iter().filter(|(_, u)| *u == which).count();
        let said = if due.is_empty() {
            Said::Quiet
        } else {
            let about = match due.as_slice() {
                [(todo, Unsent::Refused)] => About::Refused {
                    todo: (*todo).clone(),
                },
                _ => About::Several,
            };
            Said::Said {
                text: sentence(
                    count(Unsent::Refused),
                    count(Unsent::AwaitingTrust),
                    count(Unsent::Sending),
                ),
                about,
            }
        };
        let next = since
            .iter()
            .filter(|(k, _)| told.get(*k) != Some(&Unsent::Sending))
            .map(|(_, at)| at + LATE_MS)
            .min()
            .map_or(Wake::Never, |ms| Wake::At { ms, exact: true });
        let late = told
            .iter()
            .filter(|(_, u)| **u == Unsent::Sending)
            .map(|(k, _)| k.clone())
            .collect();
        Stepped {
            outbox: Outbox { since, told },
            said,
            next,
            late,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_act_is_late_once_it_has_been_on_its_way_for_the_limit() {
        let unsent = BTreeMap::from([("a".to_owned(), Unsent::Sending)]);
        let first = Outbox::default().step(&unsent, 0);
        assert!(first.late.is_empty());
        let later = first.outbox.step(&unsent, LATE_MS);
        assert_eq!(later.late, ["a"]);
        assert!(
            later
                .outbox
                .step(&BTreeMap::new(), LATE_MS + 1)
                .late
                .is_empty()
        );
    }
}
