//! The numbers a person types to write a todo, under today's model and under the links
//! (`docs/CHORES-PLAN-2026-12-16.md`, sections 1 to 3).

use prodrome_data::instant::Instant;
use prodrome_fpl::plan::{Action, Likelihood};
use prodrome_term::term::{KernelF, Term, TermF};

use super::steps;

/// What one todo asks a person to type: each count is a number, and a date or a name is none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Typed {
    pub today: usize,
    pub links: usize,
}

impl Typed {
    /// A todo with `own` numbers in its own term and `chore` days where it is a chore. Under today's
    /// model its own term and its moves hold them. Under the links its moves still do, a chore's
    /// cycle is one number, and its own term holds none.
    pub(super) fn of(own: usize, chore: bool, action: &Action) -> Typed {
        let moves = moves(action);
        Typed {
            today: own + moves,
            links: usize::from(chore) + moves,
        }
    }

    pub(super) fn add(self, other: Typed) -> Typed {
        Typed {
            today: self.today + other.today,
            links: self.links + other.links,
        }
    }
}

/// The numbers of a todo's moves: each level (the done level, and the level once a deadline has
/// passed), and each likelihood that is not the certain one a writer leaves out.
fn moves(action: &Action) -> usize {
    steps(action)
        .iter()
        .map(|step| {
            1 + usize::from(step.missed.is_some())
                + usize::from(step.done.likelihood != Likelihood::CERTAIN)
        })
        .sum()
}

/// The numbers a person typed into `spec`, the own term of a todo, in force at `now`: each level,
/// weight, exponent and length in days a layer holds, and a curve's values and its one length.
/// A recurrence counts its body, since its pending term repeats it or a term counted before.
pub(super) fn own(spec: &Term, now: Instant) -> usize {
    let TermF::Kernel(kernel) = spec.out() else {
        return 0;
    };
    match kernel {
        KernelF::Absent => 0,
        KernelF::Flat { .. } => 1,
        KernelF::Decay { .. } => 3,
        KernelF::Curve { points } => points.len() + usize::from(points.len() > 1),
        KernelF::Conj { terms, .. } => 1 + terms.iter().map(|term| own(term, now)).sum::<usize>(),
        KernelF::Least { terms } => terms.iter().map(|term| own(term, now)).sum(),
        KernelF::Mean { members, .. } => {
            1 + members
                .iter()
                .map(|member| 1 + own(&member.term, now))
                .sum::<usize>()
        }
        KernelF::Offset { term, .. }
        | KernelF::Shift { term, .. }
        | KernelF::Importance { term, .. }
        | KernelF::Periodic { term, .. } => 1 + own(term, now),
        KernelF::Within { term, .. } => 2 + own(term, now),
        KernelF::Gate { gate, body } => own(gate, now) + own(body, now),
        KernelF::After {
            term,
            pending,
            needs,
            ..
        } => own(term, now) + own(pending, now) + usize::from(needs.is_some()),
        KernelF::Recur { term, .. } => own(term, now),
        KernelF::Piecewise(schedule) => own(schedule.at(now), now),
        KernelF::OffsetBy { delta, term } => own(delta, now) + own(term, now),
    }
}
