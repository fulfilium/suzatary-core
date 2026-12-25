//! What an `Again` line sets aside, read over descent: every line beneath it that descends from
//! its question, and the question too for an edit; a line concurrent with the question, or with
//! the `Again`, is never set aside, and an edit's `Again` sets nothing aside until its own
//! question takes it up.

use std::collections::BTreeSet;

use prodrome_data::topo::reach;
use suzatary_conversations::secretary::store::Rewind;

/// The positions the `Again` at `again` sets aside, `question` asked again `how`, over `len` lines
/// in causal order, each resting on what `rests_on` gives; `takes_up(line, again)`: whether a line
/// resting on it alone is the edit's own question.
#[must_use]
pub fn aside<'a>(
    rests_on: impl Fn(usize) -> &'a [usize],
    takes_up: impl Fn(usize, usize) -> bool,
    len: usize,
    question: usize,
    again: usize,
    how: Rewind,
) -> BTreeSet<usize> {
    if how == Rewind::Edit
        && !(again + 1..len).any(|at| rests_on(at) == [again] && takes_up(at, again))
    {
        return BTreeSet::new();
    }
    let edges = |at: usize| rests_on(at).iter().copied();
    let beneath = reach(edges(again), |&at| edges(at));
    let mut descends = resting(&rests_on, question, again);
    if how == Rewind::Edit {
        descends.insert(question);
    }
    descends.intersection(&beneath).copied().collect()
}

/// The lines before `end` that rest on the line at `on`, directly or not. The order places every
/// line after what it rests on, so one pass forward finds them all.
pub(crate) fn resting<'a>(
    rests_on: impl Fn(usize) -> &'a [usize],
    on: usize,
    end: usize,
) -> BTreeSet<usize> {
    let mut found = BTreeSet::new();
    for at in on + 1..end {
        if rests_on(at)
            .iter()
            .any(|parent| *parent == on || found.contains(parent))
        {
            found.insert(at);
        }
    }
    found
}
