//! Core's merge queue as `scripts/core-settings.sh` sets it, in shadow: on, with `live` posted by
//! the box and not required.

use crate::Error;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Duration;

/// The queue's ruleset, its status check timeout at least the live half plus one poll.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Settings {
    timeout_minutes: u64,
}

/// The ruleset's name in core.
pub(crate) const RULESET: &str = "master-merge-queue";

impl Settings {
    /// Refused below `least`: the queue would take a head as failed while the box still judged it.
    pub(crate) fn new(timeout_minutes: u64, least: u64) -> Result<Settings, Error> {
        if timeout_minutes < least {
            return Err(Error::Said(format!(
                "a status check timeout of {timeout_minutes} minutes is below the live half plus \
                 one poll, {least} minutes, so the queue would eject every head the box judges."
            )));
        }
        Ok(Settings { timeout_minutes })
    }

    /// The least timeout in minutes, above the live half plus one `poll`. The live half's time is
    /// the sum of its steps' longest times in the train's logs: an upper bound, since its lanes
    /// overlap. `list` is `merge-gate.sh --list`; `logs` are the live half's logs, read by
    /// [`timed`]. A step no log times is an error.
    pub(crate) fn least(list: &str, logs: &[String], poll: Duration) -> Result<u64, Error> {
        let steps: Vec<&str> = list
            .lines()
            .filter_map(
                |line| match line.split_whitespace().collect::<Vec<_>>()[..] {
                    ["live", _, _, name, ..] => Some(name),
                    _ => None,
                },
            )
            .collect();
        let mut longest: BTreeMap<&str, u64> = BTreeMap::new();
        for line in logs.iter().flat_map(|log| log.lines()) {
            if let Some((name, seconds)) = timed(line)
                && let Some(name) = steps.iter().copied().find(|step| *step == name)
            {
                let at = longest.entry(name).or_insert(0);
                *at = (*at).max(seconds);
            }
        }
        let untimed: Vec<&str> = steps
            .iter()
            .copied()
            .filter(|step| !longest.contains_key(step))
            .collect();
        if steps.is_empty() || !untimed.is_empty() {
            return Err(Error::Said(format!(
                "no log of the train times the live step(s) {}, so the live half's time is \
                 unknown: run the nightly gate (scripts/train.sh nightly), then ask again.",
                untimed.join(" ")
            )));
        }
        let seconds = longest.values().sum::<u64>() + poll.as_secs();
        Ok(seconds / 60 + 1)
    }

    /// The ruleset of section 10's experiment, with no required status: the queue groups three
    /// to five entries and merges a group when its deepest head is green, and an administrator
    /// still pushes master past it (the train's publish), until the cut-over empties the bypass
    /// list and requires `live`. It requires no review: core has one login, which authors every
    /// pull request, and GitHub refuses an approval of one's own. The maintainer admits a pull
    /// request's head on the box instead (`train admit`).
    #[must_use]
    pub(crate) fn ruleset(&self) -> Value {
        json!({
            "name": RULESET,
            "target": "branch",
            "enforcement": "active",
            "conditions": {"ref_name": {"include": ["refs/heads/master"], "exclude": []}},
            "rules": [
                {"type": "merge_queue", "parameters": {
                    "grouping_strategy": "HEADGREEN",
                    "merge_method": "MERGE",
                    "min_entries_to_merge": 3,
                    "max_entries_to_merge": 5,
                    "min_entries_to_merge_wait_minutes": 2,
                    "max_entries_to_build": 5,
                    "check_response_timeout_minutes": self.timeout_minutes,
                }},
            ],
            "bypass_actors": [{"actor_type": "RepositoryRole", "actor_id": 5, "bypass_mode": "always"}],
        })
    }
}

/// A step's row in the gate's table (`merge-gate.sh` prints `%-16s %s  %4ds%s`): its name and
/// seconds, from `<step> ok <n>s`, `<step> FAILED (<code>) <n>s` or `<step> missed (<code>) <n>s`,
/// each perhaps followed by a note. A kept step's `<step> ok  kept` has no time, and any other
/// line is no row.
#[must_use]
pub(crate) fn timed(line: &str) -> Option<(&str, u64)> {
    fn digits(word: &str) -> bool {
        !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit())
    }
    fn coded(rest: &str) -> Option<&str> {
        let coded = ["FAILED (", "missed ("]
            .iter()
            .find_map(|said| rest.strip_prefix(said))?;
        let (code, rest) = coded.split_once(") ")?;
        digits(code).then_some(rest)
    }
    let (name, rest) = line.split_once(' ')?;
    let rest = rest.trim_start();
    let rest = rest.strip_prefix("ok ").or_else(|| coded(rest))?;
    let seconds = rest.split_whitespace().next()?.strip_suffix('s')?;
    if name.is_empty() || !digits(seconds) {
        return None;
    }
    seconds.parse().ok().map(|seconds| (name, seconds))
}
