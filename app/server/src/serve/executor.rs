//! The executor: the one code that performs a tap or an ask.
//!
//! A tap is a `Tapped` the inbox holds, an ask an `Asked` the asks hold. A tab posts either, and
//! [`executing`] performs it: it reads the taps no response answers and then the asks no answer
//! rests on, one pass at a time, and holds no lock while an effect runs.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use prodrome_data::instant::{Instant as Utc, instant_of};
use suzatary_base::capability::Secret;
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::reference::{MailHash, ProposalRef, Reference};
use suzatary_base::refusal::Refusal;
use suzatary_inbox::secretary::executor::{self, Act, Executor, Looked, Pending};
use suzatary_inbox::secretary::inbox::{self, Object, ProposalId};
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_inbox::secretary::responded::{Performed, Tried};
use suzatary_inbox::secretary::sealed_value::SealedValue;
use suzatary_inbox::secretary::tap_answer::TapAnswer as Asked;
use suzatary_inbox::secretary::turn::Work;
use suzatary_lines::secretary::transcript;
use suzatary_mail::mail::mailbox::Query;
use suzatary_signatures::signatures::{Endorsement, Keeping, Tap};

use super::{State, locks};
use crate::secretary::routes::{self, Effectors, TapAnswer};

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
/// How long it sleeps while a tap waits for the filing bound or for a reading of Sent.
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
    ) -> Result<Option<ConversationId>, Refusal> {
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
                        secrets: &self.secret_writer(),
                        verify: self.verify.as_ref(),
                        checks: self.checks.as_ref(),
                        signing: self.signing.as_ref(),
                        edits,
                        forget: self.forget.as_ref(),
                        enrolling,
                        consents: self.entering.as_ref(),
                    };
                    match order {
                        Order::Tap { note, answer } => {
                            routes::tap(caps, &effectors, tap, cards, card, note, answer)
                        }
                        Order::Fix => routes::fix(caps, &effectors, tap, card).map(|()| None),
                        Order::Dismiss { reason } => {
                            routes::dismiss(caps, tap, card, reason).map(|()| None)
                        }
                        Order::Drop { reason } => {
                            routes::drop_session(caps, tap, card, reason).map(|()| None)
                        }
                    }
                })
            })
        });
        let performed = performed.inspect(|opened| {
            self.heard(id);
            if let Some(opened) = opened {
                self.heard(opened);
            }
            if matches!(order, Order::Tap { .. } | Order::Fix) {
                self.notice();
            }
        });
        // A tap whose answer never reached the page is diagnosed from this line.
        let ms = started.elapsed().as_millis();
        match &performed {
            Ok(_) => tracing::info!(conversation = %id, index = card.index, ms, "tap"),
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

/// What a stored tap asks, with a sealed value opened by the card's key.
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
        Asked::Check => return Err(Refusal::conflict("a check of Sent is no longer asked")),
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
}

impl OwnedOrder {
    fn performed(
        &self,
        state: &State,
        tap: &Tap,
        card: &ProposalRef,
    ) -> Result<Option<ConversationId>, Refusal> {
        state.perform(
            tap,
            card,
            &match self {
                OwnedOrder::Tap { note, answer } => Order::Tap { note, answer },
                OwnedOrder::Fix => Order::Fix,
                OwnedOrder::Dismiss(reason) => Order::Dismiss { reason },
                OwnedOrder::Drop(reason) => Order::Drop { reason },
            },
        )
    }
}

/// Whether the account's Sent holds the message whose `Message-ID` is the proposal's effect. The
/// index not holding it is an answer only once a sync that began after `shown` read the account.
fn look(state: &State, object: &Object, shown: Utc) -> Looked {
    let effect = object.id.effect();
    let Ok(query) = Query::new(format!("mid:/^{effect}@/")) else {
        return Looked::Unread;
    };
    // Asked before the search, so a sync that ends between the two is not taken for one it saw.
    let read = sent_read(state, object, shown);
    match state
        .first
        .caps
        .secretary
        .mail
        .search(&query, None, 1, None)
    {
        Ok(rows) => match (rows.first(), read) {
            (Some(row), _) => MailHash::new(row.hash.clone()).map_or(Looked::Unread, |hash| {
                Looked::Found(Reference::Mail { hash })
            }),
            (None, true) => Looked::Missing,
            (None, false) => Looked::Unread,
        },
        Err(_) => Looked::Unread,
    }
}

/// Whether the index holds what the sending account's Sent held at `shown`. An address no account
/// sends as is held by none, and its send is refused in words.
fn sent_read(state: &State, object: &Object, shown: Utc) -> bool {
    let from = match &object.asked.proposal {
        Proposal::Email(draft) => &draft.account,
        Proposal::Forward(forward) => &forward.account,
        Proposal::Changes(_)
        | Proposal::Act(_)
        | Proposal::Remember { .. }
        | Proposal::Decide(_) => return true,
    };
    let live = state.live();
    let Some(account) = live.accounts.sender(from) else {
        return true;
    };
    match state.first.caps.secretary.sync.last() {
        Ok(Some(synced)) => {
            let now = instant_of(state.first.caps.secretary.clock.now());
            synced.report.read_after(&account.email, shown, now)
        }
        Ok(None) => false,
        Err(failed) => {
            tracing::warn!("executor: the last sync did not read: {}", failed.0);
            false
        }
    }
}

/// Perform what a pass finds due: every tap no response answers, then every ask no answer rests on.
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
    carry(state)?;
    destroy_settled_keys(state)?;
    let asking = super::asking::pass(state)?;
    Ok(due.waiting || asking)
}

/// Do the box's own work: make each change whose yes still holds, and ask for every other. The
/// inbox is read again, after the taps of this pass.
fn carry(state: &State) -> Result<(), Refusal> {
    let caps = state.first.caps.secretary;
    let version = state.stamp.build();
    let fold = inbox::fold(caps.inbox)?;
    for object in fold.objects() {
        let Some(owed) = object.owed(&version) else {
            continue;
        };
        let (by, performed) = match owed {
            Work::Perform(carried) => (
                carried.yes().by.clone(),
                state.with_cards(|_, cards| routes::carried(cards, &carried))?,
            ),
            Work::Ask(asking) => (transcript::writer(), asking.into()),
        };
        inbox::submit(caps.inbox, &object.id, &by, caps.clock.now(), performed)?;
        state.heard(&object.asked.asked.conversation);
    }
    Ok(())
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

/// Write `outcome` as the response to the card, if the card still takes one.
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
    run.hand(held);
    let performed = order_of(state, &held.object.id, &held.tap.answer)
        .and_then(|order| order.performed(state, &witness, &card));
    match performed {
        Ok(_) if matches!(held.tap.answer, Asked::Fix) => answer_fix(state, held),
        Ok(_) => {}
        Err(refusal) => {
            let reason = refusal.message().to_owned();
            record(state, held, Performed::Tried(Tried::NotSent { reason }));
        }
    }
    run.answered(state, held);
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
        record(
            state,
            held,
            Performed::Tried(Tried::Lacks {
                lacking: lacking.clone(),
            }),
        );
    }
}

/// One run of the executor, and when it began.
pub(crate) struct Run {
    executor: Mutex<Executor>,
    started: Instant,
}

impl Run {
    pub(crate) fn begun() -> Self {
        Self {
            executor: Mutex::new(Executor::default()),
            started: Instant::now(),
        }
    }

    /// One begun as long ago as the filing bound.
    #[cfg(any(feature = "fixture", feature = "nothing"))]
    pub(crate) fn past_the_bound() -> Self {
        let begun = Self::begun();
        Self {
            started: begun
                .started
                .checked_sub(executor::MAIL_FILING)
                .expect("the machine is older than the bound"),
            ..begun
        }
    }

    fn hand(&self, held: &Pending<'_>) {
        locks::held(&self.executor).hand(held, self.started.elapsed());
    }

    /// Reads back what the inbox holds of `held`'s card now that its effect ran.
    fn answered(&self, state: &State, held: &Pending<'_>) {
        match inbox::fold(state.first.caps.secretary.inbox) {
            Ok(fold) => {
                if let Some(object) = fold.get(&held.object.id) {
                    locks::held(&self.executor).answered(held, object);
                }
            }
            Err(refusal) => {
                let card = &held.object.id;
                tracing::warn!(%card, "executor: the answer did not read back: {refusal}");
            }
        }
    }

    fn due<'f>(&self, state: &State, fold: &'f inbox::Fold) -> executor::Due<'f> {
        let now = state.first.caps.secretary.clock.now();
        let elapsed = self.started.elapsed();
        locks::held(&self.executor).due(fold, now, elapsed, |object, shown| {
            look(state, object, instant_of(now) - elapsed + shown)
        })
    }
}

/// Perform every tap the inbox holds, now and each time a tap is nudged.
pub(crate) async fn executing(state: State) {
    let run = Arc::clone(&state.run);
    let mut asleep = Duration::ZERO;
    loop {
        tokio::select! {
            () = state.executing.notified() => {}
            () = tokio::time::sleep(asleep) => {}
        }
        let (working, run) = (state.clone(), Arc::clone(&run));
        asleep = match tokio::task::spawn_blocking(move || pass(&working, &run)).await {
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
