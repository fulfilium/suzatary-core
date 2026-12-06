//! The executor: the one code that performs a tap.
//!
//! A tap is a `Tapped` the inbox holds. The tap route writes one and performs it here; a tab's
//! posted one is performed by [`executing`], which reads the taps no response answers.

use std::time::{Duration, Instant};

use prodrome_data::event::Hash;
use suzatary_base::reference::{MailHash, ProposalRef, Reference};
use suzatary_base::refusal::Refusal;
use suzatary_inbox::secretary::executor::{self, Act, Executor, Looked, Pending};
use suzatary_inbox::secretary::inbox::{self, Object};
use suzatary_inbox::secretary::inbox_event::{InboxEvent, Said};
use suzatary_inbox::secretary::responded::{Performed, Tried};
use suzatary_inbox::secretary::tap_answer::TapAnswer as Asked;
use suzatary_mail::mail::mailbox::{Mailbox, Query};
use suzatary_signatures::signatures::{Keeping, Tap};

use super::State;
use crate::secretary::routes::{self, AfterTap, Effectors, TapAnswer};

/// What a tap asks of its card.
pub(crate) enum Order<'a> {
    Tap {
        note: &'a str,
        answer: &'a TapAnswer,
    },
    Fix,
    Dismiss {
        reason: &'a str,
    },
    Drop {
        reason: &'a str,
    },
}

/// How long the loop sleeps when nothing waits on the filing bound and nothing nudged it.
const IDLE: Duration = Duration::from_mins(1);
/// How long it sleeps while a tap held at the start waits for the filing bound.
const WAITING: Duration = Duration::from_secs(5);

impl State {
    /// Perform `order` on `card` as `tap`, the one place a tap's effect is run, and tell what
    /// listens.
    pub(crate) fn perform(
        &self,
        tap: &Tap,
        card: &ProposalRef,
        order: &Order<'_>,
    ) -> Result<AfterTap, Refusal> {
        let started = Instant::now();
        let id = &card.conversation;
        let performed = self.enrolling(|enrolling| {
            self.editing(tap.who().as_str(), |edits| {
                self.with_cards(|caps, cards| {
                    let effectors = Effectors {
                        post: self.postman.as_ref(),
                        reveal: self.reveal.as_ref(),
                        performer: self.acting.as_ref(),
                        secrets: self.secrets.as_ref(),
                        verify: self.verify.as_ref(),
                        checks: self.checks.as_ref(),
                        signing: self.signing.as_ref(),
                        edits,
                        forget: self.forget.as_ref(),
                        enrolling,
                        consents: self.consenting.as_ref(),
                    };
                    match order {
                        Order::Tap { note, answer } => {
                            routes::tap(caps, &effectors, tap, cards, card, note, answer)
                        }
                        Order::Fix => routes::fix(caps, &effectors, tap, cards, card),
                        Order::Dismiss { reason } => {
                            routes::dismiss(caps, tap, cards, card, reason).map(|conversation| {
                                AfterTap {
                                    conversation,
                                    opened: None,
                                }
                            })
                        }
                        Order::Drop { reason } => routes::drop_session(
                            caps, tap, cards, card, reason,
                        )
                        .map(|conversation| AfterTap {
                            conversation,
                            opened: None,
                        }),
                    }
                })
            })
        });
        let performed = performed.inspect(|after| {
            self.heard(id);
            if let Some(opened) = &after.opened {
                self.heard(opened);
            }
            if matches!(order, Order::Tap { .. } | Order::Fix) {
                self.notice();
            }
        });
        // A tap whose answer never reached the page is diagnosed from this line.
        let ms = started.elapsed().as_millis();
        match &performed {
            Ok(after) => {
                let now = after
                    .conversation
                    .proposals
                    .iter()
                    .find(|p| p.index == card.index)
                    .map(|p| p.state);
                tracing::info!(conversation = %id, index = card.index, state = ?now, ms, "tap");
            }
            Err(refusal) => {
                tracing::warn!(conversation = %id, index = card.index, ms, refused = %refusal, "tap");
            }
        }
        performed
    }

    /// `work` given the registrar of a device card's key, when the deployment keeps keys on any
    /// chain.
    fn enrolling<T>(
        &self,
        work: impl FnOnce(Option<suzatary_signatures::signatures::Enrolling<'_>>) -> T,
    ) -> T {
        let keyed = match self.keeping() {
            Keeping::Keyed(keyed) => Some(keyed.map(|chain| chain.store)),
            Keeping::Keyless => None,
        };
        let enrolling = self
            .keys
            .as_deref()
            .zip(keyed.as_ref())
            .map(
                |(keys, chains)| suzatary_signatures::signatures::Enrolling {
                    chains,
                    root: keys.root(),
                },
            );
        work(enrolling)
    }

    /// Write the owner's tap of the card as the inbox's own object, so the executor holds it.
    pub(crate) fn file_tap(
        &self,
        tap: &Tap,
        proposal: &inbox::ProposalId,
        answer: Asked,
    ) -> Result<Hash, Refusal> {
        let caps = self.first.caps;
        Ok(caps.secretary.inbox.append(InboxEvent {
            proposal: proposal.clone(),
            at: caps.secretary.clock.now(),
            actor: tap.who().clone(),
            said: Said::Tapped(answer),
        })?)
    }

    /// Wake [`executing`] to read the taps it holds.
    pub(crate) fn tapped(&self) {
        self.executing.notify_one();
    }
}

/// What a stored tap asks, as the order the tap route gives.
fn order_of(answer: &Asked) -> OwnedOrder {
    match answer {
        Asked::Perform { note, always } => OwnedOrder::Tap {
            note: note.clone(),
            answer: if *always {
                TapAnswer::Always
            } else {
                TapAnswer::Plain
            },
        },
        Asked::Dismiss { reason } => OwnedOrder::Dismiss(reason.clone()),
        Asked::Drop { reason } => OwnedOrder::Drop(reason.clone()),
    }
}

enum OwnedOrder {
    Tap { note: String, answer: TapAnswer },
    Dismiss(String),
    Drop(String),
}

impl OwnedOrder {
    fn performed(&self, state: &State, tap: &Tap, card: &ProposalRef) -> Result<AfterTap, Refusal> {
        state.perform(
            tap,
            card,
            &match self {
                OwnedOrder::Tap { note, answer } => Order::Tap { note, answer },
                OwnedOrder::Dismiss(reason) => Order::Dismiss { reason },
                OwnedOrder::Drop(reason) => Order::Drop { reason },
            },
        )
    }
}

/// Whether the account's Sent holds the message whose `Message-ID` is the proposal's effect.
fn look(mail: &dyn Mailbox, object: &Object) -> Looked {
    let effect = object.id.effect();
    let Ok(query) = Query::new(format!("mid:/^{effect}@/")) else {
        return Looked::Unread;
    };
    match mail.search(&query, None, 1, None) {
        Ok(rows) => rows.first().map_or(Looked::Missing, |row| {
            MailHash::new(row.hash.clone()).map_or(Looked::Unread, |hash| {
                Looked::Found(Reference::Mail { hash })
            })
        }),
        Err(_) => Looked::Unread,
    }
}

/// Perform what a pass finds due: every tap no response answers.
fn pass(state: &State, run: &Run) -> Result<bool, Refusal> {
    let caps = state.first.caps;
    let fold = inbox::fold(caps.secretary.inbox)?;
    let due = run.due(state, &fold);
    for (held, act) in &due.acts {
        match act {
            Act::Perform => perform_held(state, held),
            Act::Record(done) => record(state, held, Performed::Done(done.clone())),
        }
    }
    Ok(due.waiting)
}

/// Write `outcome` as the response to the card, under the inbox's hold.
fn record(state: &State, held: &Pending<'_>, outcome: Performed) {
    let caps = state.first.caps;
    let recorded = inbox::submit(
        caps.secretary.inbox,
        &held.object.id,
        &held.tap.actor,
        caps.secretary.clock.now(),
        |_| Ok(outcome),
    );
    if let Err(refusal) = recorded {
        tracing::warn!(card = %held.object.id, refused = %refusal, "executor: not recorded");
    }
}

/// Perform one held tap; a refusal that recorded nothing is recorded as the tap's outcome, so a
/// tap is answered once, in words, and never read again.
fn perform_held(state: &State, held: &Pending<'_>) {
    let witness = Tap::of_stored(held.tap.actor.clone());
    let card = held.object.asked.asked.clone();
    if let Err(refusal) = order_of(&held.tap.answer).performed(state, &witness, &card) {
        let reason = refusal.message().to_owned();
        record(state, held, Performed::Tried(Tried::NotSent { reason }));
    }
}

/// One run of the executor: what it held at its start, and when that was.
pub(crate) struct Run {
    executor: Executor,
    started: Instant,
}

impl Run {
    fn due<'f>(&self, state: &State, fold: &'f inbox::Fold) -> executor::Due<'f> {
        let caps = state.first.caps;
        self.executor.due(
            fold,
            caps.secretary.clock.now(),
            self.started.elapsed(),
            |object| look(caps.secretary.mail, object),
        )
    }
}

/// What the tap route may do with the card it wrote a tap of.
pub(crate) enum Gate {
    /// The run decided to perform it: the route performs its own tap.
    Perform,
    /// The run looks first, waits, has not started, or recorded the effect found: the route
    /// performs nothing and answers the card as it stands.
    Held,
}

impl State {
    /// The run, begun by the first read of the inbox: the loop's start, or a tap route's before it
    /// writes its tap, so a tap written first is never taken for one the run held at its start.
    pub(crate) fn started(&self) -> Result<&Run, Refusal> {
        if let Some(run) = self.run.get() {
            return Ok(run);
        }
        let fold = inbox::fold(self.first.caps.secretary.inbox)?;
        Ok(self.run.get_or_init(|| Run {
            executor: Executor::start(&fold),
            started: Instant::now(),
        }))
    }

    /// The executor's decision for `card`, which a tap route asks before it performs, so no
    /// route sends what a run that died may have sent.
    pub(crate) fn gate(&self, card: &inbox::ProposalId) -> Result<Gate, Refusal> {
        let run = self.started()?;
        let fold = inbox::fold(self.first.caps.secretary.inbox)?;
        let due = run.due(self, &fold);
        let mut gate = Gate::Held;
        for (held, act) in due.acts.iter().filter(|(held, _)| held.object.id == *card) {
            match act {
                Act::Perform => gate = Gate::Perform,
                Act::Record(done) => record(self, held, Performed::Done(done.clone())),
            }
        }
        if matches!(gate, Gate::Held) {
            self.tapped();
        }
        Ok(gate)
    }
}

/// Perform every tap the inbox holds, now and each time a tap is nudged. The taps it holds when it
/// starts are the ones a run that died may have performed.
pub(crate) async fn executing(state: State) {
    loop {
        let starting = state.clone();
        match tokio::task::spawn_blocking(move || starting.started().map(drop)).await {
            Ok(Ok(())) => break,
            Ok(Err(refusal)) => tracing::warn!("executor: the inbox did not read: {refusal}"),
            Err(joined) => tracing::warn!("executor: the start did not finish: {joined}"),
        }
        tokio::time::sleep(WAITING).await;
    }
    let mut asleep = Duration::ZERO;
    loop {
        tokio::select! {
            () = state.executing.notified() => {}
            () = tokio::time::sleep(asleep) => {}
        }
        let working = state.clone();
        asleep = match tokio::task::spawn_blocking(move || {
            working.started().and_then(|run| pass(&working, run))
        })
        .await
        {
            Ok(Ok(true)) => WAITING,
            Ok(Ok(false)) => IDLE,
            Ok(Err(refusal)) => {
                tracing::warn!("executor: a pass did not finish: {refusal}");
                WAITING
            }
            Err(joined) => {
                tracing::warn!("executor: a pass did not finish: {joined}");
                WAITING
            }
        };
    }
}
