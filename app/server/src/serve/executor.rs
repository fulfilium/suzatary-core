//! The executor: the one code that performs a tap.
//!
//! A tap is a `Tapped` the inbox holds. The tap route writes one and performs it here; a tab's
//! posted one is performed by [`executing`], which reads the taps no response answers.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use suzatary_base::capability::Secret;
use suzatary_base::reference::{MailHash, ProposalRef, Reference};
use suzatary_base::refusal::Refusal;
use suzatary_inbox::secretary::executor::{self, Act, Executor, Looked, Pending};
use suzatary_inbox::secretary::inbox::{self, Object, ProposalId};
use suzatary_inbox::secretary::responded::{Performed, Tried};
use suzatary_inbox::secretary::sealed_value::SealedValue;
use suzatary_inbox::secretary::tap_answer::TapAnswer as Asked;
use suzatary_mail::mail::mailbox::{Mailbox, Query};
use suzatary_signatures::signatures::{Endorsement, Keeping, Tap};

use super::{State, locks};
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
    Check,
}

/// How long the loop sleeps when nothing waits on the filing bound and nothing nudged it.
const IDLE: Duration = Duration::from_mins(1);
/// How long it sleeps while a tap held at the start waits for the filing bound.
const WAITING: Duration = Duration::from_secs(5);

/// One tap in the count of [`State::tapping`], ended however the performing ends.
struct Performing<'a>(&'a std::sync::atomic::AtomicUsize);

impl<'a> Performing<'a> {
    fn begin(count: &'a std::sync::atomic::AtomicUsize) -> Self {
        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Self(count)
    }
}

impl Drop for Performing<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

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
        let _performing = Performing::begin(&self.tapping);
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
                        Order::Check => {
                            routes::acknowledge(caps, tap, cards, card).map(|conversation| {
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

    /// Wake [`executing`] to read the taps it holds.
    pub(crate) fn tapped(&self) {
        self.executing.notify_one();
    }
}

/// What a stored tap asks, as the order the tap route gave, with a sealed value opened by the
/// card's key.
fn order_of(state: &State, card: &ProposalId, answer: &Asked) -> Result<OwnedOrder, Refusal> {
    Ok(match answer {
        Asked::Perform { note, always } => OwnedOrder::Tap {
            note: note.clone(),
            answer: if *always {
                TapAnswer::Always
            } else {
                TapAnswer::Plain
            },
        },
        Asked::Value { note, sealed } => OwnedOrder::Tap {
            note: note.clone(),
            answer: TapAnswer::Value(opened(state, card, sealed)?),
        },
        Asked::Endorse {
            note,
            key,
            signature,
        } => OwnedOrder::Tap {
            note: note.clone(),
            answer: TapAnswer::Endorsed(Endorsement {
                key: key.clone(),
                signature: signature.clone(),
            }),
        },
        Asked::Fix => OwnedOrder::Fix,
        Asked::Dismiss { reason } => OwnedOrder::Dismiss(reason.clone()),
        Asked::Drop { reason } => OwnedOrder::Drop(reason.clone()),
        Asked::Check => OwnedOrder::Check,
    })
}

/// The value a tap sealed to the card, opened with the key the box kept for it.
fn opened(state: &State, card: &ProposalId, sealed: &SealedValue) -> Result<Secret, Refusal> {
    let key = match state.card_keys.as_deref() {
        Some(keys) => keys
            .get(card)
            .map_err(|e| Refusal::conflict(e.to_string()))?,
        None => None,
    };
    key.and_then(|key| key.open(card, sealed)).ok_or_else(|| {
        Refusal::conflict(
            "this card's key no longer opens the value, so it was not used: type it again",
        )
    })
}

enum OwnedOrder {
    Tap { note: String, answer: TapAnswer },
    Fix,
    Dismiss(String),
    Drop(String),
    Check,
}

impl OwnedOrder {
    fn performed(&self, state: &State, tap: &Tap, card: &ProposalRef) -> Result<AfterTap, Refusal> {
        state.perform(
            tap,
            card,
            &match self {
                OwnedOrder::Tap { note, answer } => Order::Tap { note, answer },
                OwnedOrder::Fix => Order::Fix,
                OwnedOrder::Dismiss(reason) => Order::Dismiss { reason },
                OwnedOrder::Drop(reason) => Order::Drop { reason },
                OwnedOrder::Check => Order::Check,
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
            Act::Perform => perform_held(state, run, held),
            Act::Record(done) => record(state, held, Performed::Done(done.clone())),
        }
    }
    destroy_settled_keys(state)?;
    Ok(due.waiting)
}

/// Destroy the key of every card that no tap can perform any more, so the values sealed to it
/// open for no one. The inbox is read again, after the taps of this pass.
fn destroy_settled_keys(state: &State) -> Result<(), Refusal> {
    let Some(keys) = state.card_keys.as_deref() else {
        return Ok(());
    };
    let held = keys.held().map_err(|e| Refusal::conflict(e.to_string()))?;
    if held.is_empty() {
        return Ok(());
    }
    let fold = inbox::fold(state.first.caps.secretary.inbox)?;
    for card in held {
        if fold
            .one(&card)
            .is_ok_and(|object| object.reading.performs())
        {
            continue;
        }
        keys.remove(&card)
            .map_err(|e| Refusal::conflict(e.to_string()))?;
    }
    Ok(())
}

/// Write `outcome` as the response to the card, under the inbox's hold.
fn record(state: &State, held: &Pending<'_>, outcome: Performed) {
    let caps = state.first.caps;
    let recorded = inbox::submit(
        caps.secretary.inbox,
        &held.object.id,
        &held.tap.actor,
        caps.secretary.clock.now(),
        outcome,
    );
    if let Err(refusal) = recorded {
        tracing::warn!(card = %held.object.id, refused = %refusal, "executor: not recorded");
    }
}

/// Where the card's coding session stands, for a drop of it.
enum Session {
    /// Fired or reported: it can be dropped.
    Open,
    /// Merged or dropped: the card's own reading already says so.
    Ended,
    /// The card started none.
    None,
}

fn session_of(state: &State, card: &ProposalRef) -> Session {
    use suzatary_inbox::coding::Session as Started;
    let caps = state.first.caps;
    match suzatary_topics::secretary::coding::started(
        caps.secretary.conversations,
        &card.conversation,
        card.index,
    ) {
        Ok(Started::Fired { .. } | Started::Reported { .. }) => Session::Open,
        Ok(Started::Merged { .. } | Started::Dropped { .. }) => Session::Ended,
        Err(_) => Session::None,
    }
}

/// Perform one held tap; a refusal that recorded nothing is recorded as the tap's outcome, so a
/// tap is answered once, in words, and never read again. A drop is answered by its session's end,
/// which the conversation holds; one of a card with no session is refused in words; one of a card
/// whose session already ended is answered by the card's settled reading.
fn perform_held(state: &State, run: &Run, held: &Pending<'_>) {
    if matches!(held.tap.answer, Asked::Drop { .. }) {
        match session_of(state, &held.object.asked.asked) {
            Session::Open => {}
            Session::Ended => return,
            Session::None => {
                let reason = "this card started no coding session, so there is nothing to drop";
                record(
                    state,
                    held,
                    Performed::Tried(Tried::NotSent {
                        reason: reason.to_owned(),
                    }),
                );
                return;
            }
        }
    }
    let witness = Tap::of_stored(held.tap.actor.clone());
    let card = held.object.asked.asked.clone();
    let performed = order_of(state, &held.object.id, &held.tap.answer)
        .and_then(|order| order.performed(state, &witness, &card));
    run.performed(held.object);
    match performed {
        Ok(_) if matches!(held.tap.answer, Asked::Fix) => answer_fix(state, held),
        Ok(_) => {}
        Err(refusal) => {
            let reason = refusal.message().to_owned();
            record(state, held, Performed::Tried(Tried::NotSent { reason }));
        }
    }
}

/// A fix performs the card that connects what the lacking card lacked, and writes its response
/// there, so the fix is answered by the card's lack as it stands: a later tap of the card tries it
/// again once the connection is made.
fn answer_fix(state: &State, held: &Pending<'_>) {
    let lacking = held
        .object
        .reading
        .shown()
        .and_then(|answer| answer.response.lacking());
    if let Some(lacking) = lacking {
        record(state, held, Performed::Tried(Tried::Lacks(lacking.clone())));
    }
}

/// One run of the executor: what it held at its start, and when that was.
pub(crate) struct Run {
    executor: Mutex<Executor>,
    started: Instant,
}

impl Run {
    /// A tap of `object` was performed now: a send that lost its answer is read for first.
    fn performed(&self, object: &Object) {
        locks::held(&self.executor).performed(object, self.started.elapsed());
    }

    fn due<'f>(&self, state: &State, fold: &'f inbox::Fold) -> executor::Due<'f> {
        let caps = state.first.caps;
        locks::held(&self.executor).due(
            fold,
            caps.secretary.clock.now(),
            self.started.elapsed(),
            |object| look(caps.secretary.mail, object),
        )
    }
}

impl State {
    /// The run, begun by the first read of the inbox, which the loop makes: a tap held by then may
    /// have been performed by a run that died.
    pub(crate) fn started(&self) -> Result<&Run, Refusal> {
        if let Some(run) = self.run.get() {
            return Ok(run);
        }
        let fold = inbox::fold(self.first.caps.secretary.inbox)?;
        Ok(self.run.get_or_init(|| Run {
            executor: Mutex::new(Executor::start(&fold)),
            started: Instant::now(),
        }))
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
