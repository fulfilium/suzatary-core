//! The poller's one transition: what the queue holds and what the box has judged, to the head it
//! judges next and the statuses it posts.

use crate::bisect::{Search, Stuck};
use crate::queue::{Admission, Head, Posted, Queue, Unit};
use crate::{Outcome, Reading};
use std::fmt;

/// What one poll does.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Poll {
    pub(crate) next: Next,
    /// Each status a head lacks, front first.
    pub(crate) posts: Vec<Posting>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Next {
    Idle,
    /// The live half of this head, whose tree has no row at the stores' digest.
    Judge(Head),
}

/// A status on a head: `success` (green) or `failure` (red), and why.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Posting {
    pub(crate) head: Head,
    pub(crate) state: Outcome,
    pub(crate) why: Why,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Why {
    /// The live half passed this tree at these stores.
    Passed,
    Failed,
    /// The live half both passed and failed this tree at these stores.
    Finding,
    /// A unit ahead of it is red, so its tree holds that unit's change.
    BehindRed,
    /// The maintainer admitted no head commit of it as it stands (`train admit`).
    Unadmitted,
    BehindUnadmitted,
}

/// The poller's transition. `judged` gives the live half's reading of a head (`Table::head`).
/// A verdict on a head stands for that head, one commit that never changes, whatever the stores
/// were when it was judged; the stores' digest decides only whether a row of another head of the
/// same tree may be reused for it. So no head is judged twice while it stands in the queue, and a
/// red search ends however often the stores move.
///
/// - Green: the deepest head is judged first, and its `success` alone merges its group.
/// - Red: every head at or behind the least red unit gets `failure`; the heads ahead of it are
///   judged in `bisect`'s order, then the rest front first, and each gets `success` once judged.
/// - A unit the maintainer did not admit gets `failure`, and so does every unit behind it,
///   unjudged: their trees hold its change.
/// - `success` goes only on a head whose own tree the live half passed, never behind a red.
/// - A head already holding the status the step would post gets none: a poll replayed posts
///   nothing new.
///
/// Laws, checked at every poll of `the_poller_drains_the_queue_by_its_laws` (`poll/laws.rs`):
/// `success` only on a head judged green or a tree judged green at these stores, no head judged
/// twice, a red searched in `bisect`'s order with a status on every head, and a replayed poll
/// posts nothing new, while the stores move between polls and during each judging.
pub(crate) fn step(queue: &Queue, judged: impl Fn(&Head) -> Reading) -> Poll {
    let admitted = queue
        .units
        .iter()
        .take_while(|unit| unit.admission == Admission::Admitted)
        .count();
    let (open, refused) = queue.units.split_at(admitted);
    let reading = |unit: &Unit| judged(&unit.head);
    let red = open.iter().position(|unit| {
        matches!(
            reading(unit),
            Reading::Agreed(Outcome::Red) | Reading::Finding
        )
    });
    let green_until = red.unwrap_or(open.len());
    let mut posts = Vec::new();
    let mut post = |unit: &Unit, state, why| {
        if unit.head.posted != Posted::Done(state) {
            posts.push(Posting {
                head: unit.head.clone(),
                state,
                why,
            });
        }
    };
    for unit in &open[..green_until] {
        if reading(unit) == Reading::Agreed(Outcome::Green) {
            post(unit, Outcome::Green, Why::Passed);
        }
    }
    for unit in &open[green_until..] {
        let why = match reading(unit) {
            Reading::Agreed(Outcome::Red) => Why::Failed,
            Reading::Finding => Why::Finding,
            Reading::Agreed(Outcome::Green) | Reading::Unjudged => Why::BehindRed,
        };
        post(unit, Outcome::Red, why);
    }
    for (n, unit) in refused.iter().enumerate() {
        let why = if n == 0 {
            Why::Unadmitted
        } else {
            Why::BehindUnadmitted
        };
        post(unit, Outcome::Red, why);
    }
    let next = match red {
        None => match open.last() {
            Some(top) if reading(top) == Reading::Unjudged => Next::Judge(top.head.clone()),
            Some(_) | None => Next::Idle,
        },
        Some(least) => searched(&open[..=least], &reading),
    };
    Poll { next, posts }
}

/// Where a search over `units` stops, its last unit red: the prefix `n` is the first `n` units,
/// and the prefix 0, the base, is green.
enum Stop {
    Probe(usize),
    Stuck,
}

impl From<Stuck> for Stop {
    fn from(_: Stuck) -> Stop {
        Stop::Stuck
    }
}

/// The next head of a red search: `bisect`'s probe from the deepest unit judged green, then each
/// unit ahead of the red one that no row judged, front first.
fn searched(units: &[Unit], reading: &impl Fn(&Unit) -> Reading) -> Next {
    let read = |(): &mut (), n: usize| -> Result<Reading, Stop> {
        Ok(match reading(&units[n - 1]) {
            Reading::Finding => Reading::Agreed(Outcome::Red),
            other => other,
        })
    };
    let probe = |(): &mut (), n: usize| -> Result<(), Stop> { Err(Stop::Probe(n)) };
    let lo = units
        .iter()
        .rposition(|unit| reading(unit) == Reading::Agreed(Outcome::Green))
        .map_or(0, |at| at + 1);
    let search = Search {
        lo,
        hi: units.len(),
    };
    match search.run(&mut (), read, probe) {
        Err(Stop::Probe(n)) => Next::Judge(units[n - 1].head.clone()),
        Ok(_) | Err(Stop::Stuck) => units
            .iter()
            .find(|unit| reading(unit) == Reading::Unjudged)
            .map_or(Next::Idle, |unit| Next::Judge(unit.head.clone())),
    }
}

/// The status's description, at most GitHub's 140 characters.
impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Why::Passed => "the live half passed this tree at the box's stores",
            Why::Failed => "the live half failed this tree at the box's stores",
            Why::Finding => {
                "the live half both passed and failed this tree at the box's stores: a finding"
            }
            Why::BehindRed => "an entry ahead of this one is red, and this tree holds its change",
            Why::Unadmitted => "the maintainer has not admitted this entry as it stands, so the box runs none of it",
            Why::BehindUnadmitted => {
                "the maintainer has not admitted an entry ahead, so the box runs none of this tree"
            }
        })
    }
}

#[cfg(test)]
mod laws;
