//! The executor's one decision: which held tap to perform now, which to look for first, which to
//! leave.
//!
//! One executor runs, on the box that fetches. A proposal with a tap it holds when it starts may
//! have been performed by a run that died before it wrote the response, so until some response
//! answers it, every tap of that proposal waits for a read of the sink's input for the effect,
//! and the effect is performed only if the read does not find it. A tap of any other proposal
//! cannot have been performed by an earlier run, so it is performed at once.
//!
//! Two effects can still happen twice. A message that the server files in Sent later than
//! `MAIL_FILING` after the executor starts is not found by the look, so it is sent again. A coding
//! session that a run started before it died, without writing the response, is started again,
//! because nothing looks for it.

use std::collections::BTreeMap;
use std::time::Duration;

use prodrome_data::event::Hash;
use prodrome_data::literal::Datetime;
use suzatary_base::reference::Reference;

use crate::secretary::inbox::{Fold, Object, ProposalId};
use crate::secretary::inbox_reading::Reading;
use crate::secretary::proposal::Proposal;
use crate::secretary::responded::Done;
use crate::secretary::tap_answer::TapAnswer;
use crate::secretary::tap_held::TapHeld;
use crate::secretary::tapped::Tapped;
use suzatary_triage::rule::Rule as _;

/// How long a message the mail server accepted takes to show in the account's Sent.
pub const MAIL_FILING: Duration = Duration::from_mins(2);

/// How a proposal's effect shows in the sink's input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sink {
    /// The effect shows in the sink's input only after `bound`; a message in Sent.
    Filed { bound: Duration },
    /// The effect is its own look: a repeat changes nothing, or the sink answers it as held.
    Immediate,
}

impl Sink {
    #[must_use]
    pub fn of(proposal: &Proposal) -> Self {
        match proposal {
            Proposal::Email(_) | Proposal::Forward(_) => Sink::Filed { bound: MAIL_FILING },
            Proposal::Changes(_)
            | Proposal::Act(_)
            | Proposal::Remember { .. }
            | Proposal::Decide(_) => Sink::Immediate,
        }
    }
}

/// What to do with one held tap now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Next {
    Perform,
    /// Read the sink's input for the effect; the read begins now, past the filing bound.
    Look,
    /// Not before the filing bound has passed since the executor started.
    Wait,
}

/// What reading the sink's input for the effect answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Looked {
    Found(Reference),
    /// A read that completed and holds no such effect.
    Missing,
    /// The read failed: nothing is known.
    Unread,
}

/// What to do with a due tap, or with any held request whose effect can be found: `R` is what a
/// found effect records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act<R = Done> {
    Perform,
    /// Record that the effect took place, perform nothing.
    Record(R),
}

/// What a card's reading lets a tap do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Perform,
    /// A conflict or an unreadable state performs nothing until a response settles it.
    Wait,
    /// The card is settled: the settled response is the tap's answer, and nothing is performed.
    Moot,
}

/// What the card's reading lets `tap` do. A drop ends a coding session the card started, which a
/// settled card still holds (the card reads acted once the session is fired), so it waits on no
/// response of the card; the session says whether it can still go.
#[must_use]
pub fn verdict(object: &Object, tap: &TapHeld, now: Datetime) -> Verdict {
    match (&object.reading, &tap.answer) {
        (Reading::Conflict(_) | Reading::Unreadable(_), _) => Verdict::Wait,
        (Reading::Standing | Reading::One(_), TapAnswer::Drop { .. }) => Verdict::Perform,
        // A check of Sent was a tap until the executor read Sent itself; a stored one asks nothing.
        (Reading::Standing | Reading::One(_), TapAnswer::Check) => Verdict::Moot,
        (
            Reading::Standing | Reading::One(_),
            TapAnswer::Perform { .. }
            | TapAnswer::Value { .. }
            | TapAnswer::Endorse { .. }
            | TapAnswer::Fix
            | TapAnswer::Dismiss { .. },
        ) => {
            if (Tapped { now }).holds(object) {
                Verdict::Perform
            } else {
                Verdict::Moot
            }
        }
    }
}

/// The responses a proposal holds: what separates a proposal no run has answered from one a
/// response has since settled or retried.
fn answers(object: &Object) -> Vec<Hash> {
    object
        .reading
        .answers()
        .into_iter()
        .map(|answer| answer.name)
        .collect()
}

/// A proposal whose effect may be in the sink's input already: the responses it held then, and
/// when, as the time since the run started, the effect may have been handed to the sink.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Unlooked {
    answers: Vec<Hash>,
    since: Duration,
}

/// One run of the executor, and the proposals it holds a tap of that may have been performed
/// already: those held when it started, and those whose send lost its answer.
#[derive(Debug, Clone, Default)]
pub struct Executor {
    unlooked: BTreeMap<ProposalId, Unlooked>,
}

impl Executor {
    #[must_use]
    pub fn start(fold: &Fold) -> Self {
        Self {
            unlooked: fold
                .objects()
                .filter(|object| !object.taps.is_empty())
                .map(|object| {
                    (
                        object.id.clone(),
                        Unlooked {
                            answers: answers(object),
                            since: Duration::ZERO,
                        },
                    )
                })
                .collect(),
        }
    }

    /// A tap of `object` was performed `elapsed` after this run started. Until a response answers
    /// the proposal, the sink's input is read for the effect before it is performed again: a send
    /// whose answer was lost may have gone, and the account's Sent shows it past the filing bound.
    pub fn performed(&mut self, object: &Object, elapsed: Duration) {
        if let Sink::Filed { .. } = Sink::of(&object.asked.proposal) {
            self.unlooked.insert(
                object.id.clone(),
                Unlooked {
                    answers: answers(object),
                    since: elapsed,
                },
            );
        }
    }

    /// `elapsed` is the time since this run started.
    fn next(&self, object: &Object, sink: Sink, elapsed: Duration) -> Next {
        match (sink, self.unlooked.get(&object.id)) {
            (Sink::Filed { bound }, Some(unlooked)) if unlooked.answers == answers(object) => {
                if elapsed >= unlooked.since + bound {
                    Next::Look
                } else {
                    Next::Wait
                }
            }
            (Sink::Filed { .. } | Sink::Immediate, _) => Next::Perform,
        }
    }
}

/// A held tap beside the card it is on.
#[derive(Debug, Clone, Copy)]
pub struct Pending<'f> {
    pub object: &'f Object,
    pub tap: &'f TapHeld,
}

/// What a pass over the inbox does, in the order the taps were made.
#[derive(Debug, Default)]
pub struct Due<'f> {
    pub acts: Vec<(Pending<'f>, Act)>,
    /// Whether a tap waits on the filing bound or on a read that failed, so the next pass is due
    /// soon.
    pub waiting: bool,
}

impl Executor {
    /// Every tap the fold holds that no response answers, and what to do with each. A tap on a
    /// card that is settled is no work: the settled response is its answer. `look` reads the
    /// sink's input, and is called only for a tap held at the start, past the filing bound.
    #[must_use]
    pub fn due<'f>(
        &self,
        fold: &'f Fold,
        now: Datetime,
        elapsed: Duration,
        mut look: impl FnMut(&Object) -> Looked,
    ) -> Due<'f> {
        let mut pending: Vec<Pending<'f>> = fold
            .objects()
            .flat_map(|object| {
                object
                    .taps
                    .iter()
                    .filter(move |tap| verdict(object, tap, now) == Verdict::Perform)
                    .map(move |tap| Pending { object, tap })
            })
            .collect();
        pending.sort_by(|a, b| (a.tap.at, &a.tap.name).cmp(&(b.tap.at, &b.tap.name)));
        let mut due = Due::default();
        for held in pending {
            match self.next(held.object, Sink::of(&held.object.asked.proposal), elapsed) {
                Next::Perform => due.acts.push((held, Act::Perform)),
                Next::Wait => due.waiting = true,
                Next::Look => match look(held.object) {
                    Looked::Found(reference) => due.acts.push((
                        held,
                        Act::Record(Done::Found {
                            reference: reference.to_string(),
                        }),
                    )),
                    Looked::Missing => due.acts.push((held, Act::Perform)),
                    Looked::Unread => due.waiting = true,
                },
            }
        }
        due
    }
}
