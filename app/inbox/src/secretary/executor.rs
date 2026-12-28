//! The executor's one decision: which held tap to perform now, which to look for first, which to
//! leave.
//!
//! One executor runs, on the box that fetches. A mail may have gone already, whatever the box
//! holds of it: a run that died before it wrote the response sent it, this run sent it and lost
//! the answer, or the inbox came back from a copy made before the send. So a mail is always looked
//! for before it is sent, in a reading of the account's Sent that began past the filing bound, and
//! it is sent only if that reading does not hold it.
//!
//! Nothing looks for any other effect, so its tap is answered in the pass that performs it, and one
//! whose answer the store did not take is answered by the same run that it may have happened.
//!
//! An effect can still happen twice where that reading does not show it. A message can reach Sent
//! later than [`MAIL_FILING`] after the server took it. An account can keep no Sent folder the box
//! reads. A new index can reach back fewer days than the send is old. A mail plugin that could not
//! read one folder still answers a success, and says so only in words. A clock that was fast when a
//! sync began dates that reading too late. Any other effect happens twice when its run dies before
//! the response is written: a coding session is then started again.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use prodrome_data::literal::Datetime;
use suzatary_base::reference::Reference;

use crate::secretary::inbox::{Fold, Object, ProposalId};
use crate::secretary::inbox_reading::Reading;
use crate::secretary::proposal::Proposal;
use crate::secretary::responded::{Done, Responded, Tried};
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

/// What reading the sink's input for the effect answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Looked {
    Found(Reference),
    /// A reading that began after the moment asked about completed, and holds no such effect.
    Missing,
    /// No such reading completed yet: nothing is known.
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

/// Whether `answer` hands the card's own effect to its sink.
fn hands(answer: &TapAnswer) -> bool {
    match answer {
        TapAnswer::Perform { .. } | TapAnswer::Value { .. } | TapAnswer::Endorse { .. } => true,
        TapAnswer::Fix | TapAnswer::Dismiss { .. } | TapAnswer::Drop { .. } | TapAnswer::Check => {
            false
        }
    }
}

/// One run of the executor, and the cards it handed over whose effect may stand unrecorded, each
/// with when it did, as the time since the run started. A mail that went stays: the inbox can go
/// back under a run.
#[derive(Debug, Clone, Default)]
pub struct Executor {
    handed: BTreeMap<ProposalId, Duration>,
}

/// A held tap beside the card it is on.
#[derive(Debug, Clone, Copy)]
pub struct Pending<'f> {
    pub object: &'f Object,
    pub tap: &'f TapHeld,
}

/// What a pass over the inbox does, in the order the taps were made, a dismissal first.
#[derive(Debug, Default)]
pub struct Due<'f> {
    pub acts: Vec<(Pending<'f>, Act)>,
    /// Whether a tap waits on the filing bound, on a reading of the sink's input or on another tap
    /// of its card, so the next pass is due soon.
    pub waiting: bool,
}

impl Executor {
    /// `held` is handed to its sink `elapsed` after this run started. Say it before the effect
    /// runs, so one that never returns counts as handed over too.
    pub fn hand(&mut self, held: &Pending<'_>, elapsed: Duration) {
        if hands(&held.tap.answer) {
            self.handed.insert(held.object.id.clone(), elapsed);
        }
    }

    /// `object` is `held`'s card as the inbox holds it after the effect ran. Once it answers the tap,
    /// the next tap of it is performed; a mail's only where the answer says that nothing was sent.
    pub fn answered(&mut self, held: &Pending<'_>, object: &Object) {
        if !hands(&held.tap.answer) || object.taps.iter().any(|tap| tap.name == held.tap.name) {
            return;
        }
        let clear = match Sink::of(&object.asked.proposal) {
            Sink::Immediate => true,
            Sink::Filed { .. } => matches!(
                object.responses.last(),
                Some(Responded::Tried {
                    tried: Tried::NotSent { .. } | Tried::Lacks { .. } | Tried::Refused { .. },
                    ..
                })
            ),
        };
        if clear {
            self.handed.remove(&object.id);
        }
    }

    /// What to do with `held` now, `None` when it waits. A tap that sends nothing waits only for the
    /// bound, and not for a reading that may never complete.
    fn next(
        &self,
        held: Pending<'_>,
        elapsed: Duration,
        look: &mut impl FnMut(&Object, Duration) -> Looked,
    ) -> Option<Act> {
        let handed = self.handed.get(&held.object.id).copied();
        let bound = match Sink::of(&held.object.asked.proposal) {
            Sink::Filed { bound } => bound,
            Sink::Immediate => {
                return Some(if handed.is_some() && hands(&held.tap.answer) {
                    Act::Record(Done::MayHaveGone {
                        reason: "the box did not write down what came of it".to_owned(),
                    })
                } else {
                    Act::Perform
                });
            }
        };
        let shown = handed.unwrap_or(Duration::ZERO) + bound;
        match look(held.object, shown) {
            Looked::Found(reference) => Some(Act::Record(Done::Found {
                reference: reference.to_string(),
            })),
            Looked::Missing => Some(Act::Perform),
            Looked::Unread => {
                (!hands(&held.tap.answer) && elapsed >= shown).then_some(Act::Perform)
            }
        }
    }

    /// Every tap the fold holds that no response answers, and what to do with each. A tap on a
    /// card that is settled is no work: the settled response is its answer. A card has one act
    /// in a pass, since what the first comes to decides the next, and a dismissal goes first, so
    /// nothing that still waits is performed after the owner said no. A drop is decided by its
    /// session, not by the card's response, so it stands outside that. `look` reads the sink's input
    /// for an effect it shows by the given time since the run started.
    #[must_use]
    pub fn due<'f>(
        &self,
        fold: &'f Fold,
        now: Datetime,
        elapsed: Duration,
        mut look: impl FnMut(&Object, Duration) -> Looked,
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
        pending.sort_by_key(|held| {
            let dismisses = matches!(held.tap.answer, TapAnswer::Dismiss { .. });
            (!dismisses, held.tap.at, held.tap.name)
        });
        let mut due = Due::default();
        let mut carded: BTreeSet<&ProposalId> = BTreeSet::new();
        for held in pending {
            let first = match &held.tap.answer {
                TapAnswer::Drop { .. } => true,
                TapAnswer::Perform { .. }
                | TapAnswer::Value { .. }
                | TapAnswer::Endorse { .. }
                | TapAnswer::Fix
                | TapAnswer::Dismiss { .. }
                | TapAnswer::Check => carded.insert(&held.object.id),
            };
            let act = if first {
                self.next(held, elapsed, &mut look)
            } else {
                None
            };
            match act {
                Some(act) => due.acts.push((held, act)),
                None => due.waiting = true,
            }
        }
        due
    }
}
