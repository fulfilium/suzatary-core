//! A proposal filed: asked once in the inbox and drawn as a card in one conversation. Every
//! proposer files through [`file()`], and the triage agent through [`TriageCards`].

use crate::secretary::build::Chain;
use suzatary_base::capability::Datetime;
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::reference::ProposalRef;
use suzatary_base::reference::TodoRef;
use suzatary_base::refusal::Refusal;
use suzatary_base::zone::Zone;
use suzatary_conversations::secretary::store::{Asking, Entry, Kind};
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::changes::{self, Act as TodoAct, Building, Changeset};
use suzatary_inbox::secretary::correction::Correction;
use suzatary_inbox::secretary::episode::Episode;
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::inbox_event::InboxEvent;
use suzatary_inbox::secretary::inbox_reading::Reading;
use suzatary_inbox::secretary::proposal::{Proposal, Reasons};
use suzatary_inbox::secretary::proposer::Proposer;
use suzatary_inbox::secretary::responded::{Responded, Withdrawal};
use suzatary_lines::secretary::conversations;
use suzatary_lines::secretary::transcript;
use suzatary_signatures::believed::Preview;
use suzatary_store::store::{Prodrome, StoreError};

/// Where a proposal is drawn: its card's index in the conversation it was filed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filed {
    Drawn(usize),
    /// The same act asked again: the card already here, and nothing was written.
    Already(usize),
}

impl Filed {
    /// The card's index, which a tap names.
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Filed::Drawn(index) | Filed::Already(index) => index,
        }
    }
}

/// What is filed, by whom, in which conversation: everything but the instant and the stores.
#[derive(Debug, Clone)]
pub struct Filing<'a> {
    pub conversation: &'a ConversationId,
    pub proposer: Proposer,
    pub proposal: Proposal,
    pub reasons: Reasons,
    pub serves: Option<TodoRef>,
    /// The card it replaces, recorded on the line.
    pub revises: Option<usize>,
}

/// File `filing` at `at`: ask the inbox, then write a line naming the object unless the
/// conversation already draws it.
///
/// Under the inbox's hold, taken before the conversations' as the tap takes them, so no other
/// filing comes between the card's index and its line, or between a coding session and
/// [`crate::secretary::build::admitted`].
///
/// # Errors
/// [`crate::secretary::build::admitted`]'s, a conversation that cannot be read, and the
/// stores' failures to append.
pub fn file(
    conversations: conversations::Conversations<'_>,
    inbox: &dyn Prodrome<InboxEvent>,
    chains: &[Chain<'_>],
    at: Datetime,
    filing: Filing<'_>,
) -> Result<(Filed, ProposalId), Refusal> {
    let _held = inbox.locked()?;
    file_held(conversations, inbox, chains, at, filing, Card::Own)
}

/// [`file()`] as a new card, though an ended card asked the same.
///
/// # Errors
/// [`file()`]'s.
pub fn file_again(
    conversations: conversations::Conversations<'_>,
    inbox: &dyn Prodrome<InboxEvent>,
    at: Datetime,
    filing: Filing<'_>,
) -> Result<(Filed, ProposalId), Refusal> {
    let _held = inbox.locked()?;
    file_held(conversations, inbox, &[], at, filing, Card::Anew)
}

/// Which card [`file_held`] asks for.
#[derive(Clone, Copy)]
enum Card<'a> {
    /// The one its content names.
    Own,
    Anew,
    /// The one that takes this card's place, and ends it.
    InPlaceOf(&'a inbox::Object),
}

/// [`file()`], under the inbox's hold the caller has taken. The card takes the place of `old`,
/// where there is one, and ends it.
fn file_held(
    conversations: conversations::Conversations<'_>,
    inbox: &dyn Prodrome<InboxEvent>,
    chains: &[Chain<'_>],
    at: Datetime,
    filing: Filing<'_>,
    card: Card<'_>,
) -> Result<(Filed, ProposalId), Refusal> {
    let Filing {
        conversation,
        proposer,
        proposal,
        reasons,
        serves,
        revises,
    } = filing;
    if let (Proposal::Act(Act::CodingSession { .. }), Some(todo)) = (&proposal, &serves) {
        crate::secretary::build::admitted(
            &inbox::fold(inbox)?,
            &crate::secretary::coding::waiting(conversations)?,
            chains,
            at,
            todo,
        )?;
    }
    let stored = conversations::read(conversations, conversation)?;
    let index = stored.proposals.len();
    let asked = inbox::Asked {
        proposer,
        proposal,
        reasons,
        asked: ProposalRef {
            conversation: conversation.clone(),
            index,
        },
        price: serves.map_or_else(inbox::Price::unpriced, inbox::Price::Serves),
    };
    let by = transcript::writer();
    let object = match card {
        Card::Own => inbox::ask_held(inbox, asked, &by, at)?,
        Card::Anew => inbox::ask_again_held(inbox, asked, &by, at)?,
        Card::InPlaceOf(old) => inbox::ask_replacing_held(inbox, old, asked, &by, at)?,
    };
    let filed = if let Some(already) = stored
        .proposals
        .iter()
        .position(|asking| asking.object == object)
    {
        // The card that asked it first; one somebody answered or withdrew is not asked again.
        match inbox::fold(inbox)?.get(&object).map(|asked| &asked.reading) {
            Some(reading) if !matches!(reading, Reading::Standing) => {
                return Err(Refusal::conflict(format!(
                    "this was asked before, as {}, which is {}; the same act is never filed again",
                    ProposalRef {
                        conversation: conversation.clone(),
                        index: already
                    },
                    phase_said(reading),
                )));
            }
            Some(_) | None => Filed::Already(already),
        }
    } else {
        transcript::push(
            conversations,
            conversation,
            &Entry::Proposed {
                at,
                object: object.clone(),
                revises,
            },
        )?;
        Filed::Drawn(index)
    };
    if let Card::InPlaceOf(old) = card {
        inbox::withdraw_held(inbox, &old.id, &by, at, Withdrawal::Superseded)?;
    }
    Ok((filed, object))
}

/// The conversation the triage agent's cards are drawn in: one, the box's own.
#[must_use]
pub fn triage_conversation() -> ConversationId {
    ConversationId::new("triage").expect("triage is a slug")
}

/// The triage agent's one door into the Inbox: it files a changeset or a box act as the agent's
/// card, or corrects one that waits, and does nothing else, so a verb holding it can ask the owner
/// and never answer for the owner.
#[derive(Clone, Copy)]
pub struct TriageCards<'a> {
    conversations: conversations::Conversations<'a>,
    inbox: &'a dyn Prodrome<InboxEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carded {
    pub card: ProposalRef,
    /// The card's first todo, which a later write and `mark` name.
    pub todo: Option<String>,
    /// Its acts, the one just asked for last.
    pub acts: usize,
    pub how: Carding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carding {
    New,
    /// A new card holding the open card's acts about the same todo and then this one, which
    /// replaces that card.
    Joined,
    /// The open card about the same todo already asks for it: nothing was filed.
    Already,
}

impl<'a> TriageCards<'a> {
    #[must_use]
    pub fn new(
        conversations: conversations::Conversations<'a>,
        inbox: &'a dyn Prodrome<InboxEvent>,
    ) -> Self {
        Self {
            conversations,
            inbox,
        }
    }

    /// The agent's conversation, opened when no card of it was filed yet.
    fn opened(&self, at: Datetime) -> Result<ConversationId, Refusal> {
        let conversation = triage_conversation();
        opened(
            self.conversations,
            &conversation,
            "Proposed by the triage agent",
            &Proposer::Triage,
            at,
        )?;
        Ok(conversation)
    }

    /// File a card to ignore `sender`, one per sender: the one waiting is answered with, and
    /// after a no there is none.
    ///
    /// # Errors
    /// [`Refusal::conflict`] for a sender the owner has answered about, and the stores' failures.
    pub fn file_noise(
        &self,
        at: Datetime,
        sender: &str,
        message: String,
        reasons: Reasons,
    ) -> Result<ProposalRef, Refusal> {
        let conversation = self.opened(at)?;
        let _held = self.inbox.locked()?;
        let fold = inbox::fold(self.inbox)?;
        let drawn = conversations::read(self.conversations, &conversation)?.proposals;
        match said(&fold, &drawn, &Subject::Sender(sender)) {
            Said::Waits(open) | Said::Joins(open) => return Ok(open.asked.asked.clone()),
            Said::Answered(answered) => {
                return Err(Refusal::conflict(format!(
                    "the owner has already answered about this sender, as {}, which is {}; {}",
                    answered.asked.asked,
                    phase_said(&answered.reading),
                    Subject::Sender(sender).asked_again_when(),
                )));
            }
            Said::Nothing => {}
        }
        let (filed, _) = file_held(
            self.conversations,
            self.inbox,
            &[],
            at,
            Filing {
                conversation: &conversation,
                proposer: Proposer::Triage,
                proposal: Proposal::Act(Act::Noise {
                    sender: sender.to_owned(),
                    message,
                }),
                reasons,
                serves: None,
                revises: None,
            },
            Card::Own,
        )?;
        Ok(ProposalRef {
            conversation,
            index: filed.index(),
        })
    }

    /// Keeping one card per subject: a failure the open card notes files nothing, nor does a
    /// write whose every act it already asks for, or a card it revises asked for on the same
    /// sources; other acts on the same todo join the card in one that replaces it. `check` refuses
    /// now a card the tap would refuse.
    ///
    /// # Errors
    /// [`Refusal::conflict`] for a failure the owner said no to, or a write an answered card
    /// already asked for on the same sources; [`Refusal::bad_request`] for a failure that began
    /// after `at`'s day; `check`'s refusal; and the stores' failures.
    pub fn file(
        &self,
        at: Datetime,
        changeset: Changeset,
        reasons: Reasons,
        serves: Option<TodoRef>,
        zone: Zone,
        check: &dyn Fn(&Changeset) -> Result<(), Refusal>,
    ) -> Result<Carded, Refusal> {
        let conversation = self.opened(at)?;
        let _held = self.inbox.locked()?;
        let fold = inbox::fold(self.inbox)?;
        let subject = Subject::of(&changeset, &reasons, zone);
        // A later day would outlast every no, as if the failure had always just begun again.
        if let Subject::Failure { episode, .. } = &subject
            && episode.since() > zone.day(prodrome_data::instant::instant_of(at))
        {
            return Err(Refusal::bad_request("`failing_since` is a day yet to come"));
        }
        let drawn = conversations::read(self.conversations, &conversation)?.proposals;
        let open = match said(&fold, &drawn, &subject) {
            Said::Waits(waiting) => {
                let card = triage_card(waiting);
                return Ok(Carded {
                    card: waiting.asked.asked.clone(),
                    todo: card.and_then(first_todo).map(|(_, todo)| todo.to_owned()),
                    acts: card.map_or(0, |card| card.acts().len()),
                    how: Carding::Already,
                });
            }
            Said::Joins(object) => triage_card(object).map(|standing| (object, standing)),
            Said::Answered(answered) => {
                return Err(Refusal::conflict(format!(
                    "this was asked before, as {}, which is {}; {}",
                    answered.asked.asked,
                    phase_said(&answered.reading),
                    subject.asked_again_when(),
                )));
            }
            Said::Nothing => None,
        };
        let (changeset, reasons) = match open {
            None => (changeset, reasons),
            Some((object, standing)) => {
                joined(&fold, &drawn, object, standing, &changeset, &reasons)?
            }
        };
        check(&changeset)?;
        let (acts, todo) = (
            changeset.acts().len(),
            first_todo(&changeset).map(|(_, todo)| todo.to_owned()),
        );
        let old = open.map(|(old, _)| old);
        let (filed, _) = self.carded(at, &conversation, changeset, reasons, serves, old)?;
        let how = match (old, filed) {
            (Some(_), _) => Carding::Joined,
            (None, Filed::Already(_)) => Carding::Already,
            (None, Filed::Drawn(_)) => Carding::New,
        };
        let card = ProposalRef {
            conversation,
            index: filed.index(),
        };
        Ok(Carded {
            card,
            todo,
            acts,
            how,
        })
    }

    /// Puts the corrected card in the place of `card`, which waits for the same tap.
    ///
    /// A card is corrected once until the agent adds to it: only a correction revises a card
    /// without adding an act, so such a card is one already.
    ///
    /// # Errors
    /// [`standing_card`]'s, [`Correction::of`]'s and the tap's own refusals;
    /// [`Refusal::conflict`] for a card that is a correction already; and the stores' failures.
    pub fn correct(
        &self,
        at: Datetime,
        card: &ProposalRef,
        correction: &Correction,
        chain: &Preview,
        building: &Building<'_>,
    ) -> Result<ProposalRef, Refusal> {
        let _held = self.inbox.locked()?;
        let fold = inbox::fold(self.inbox)?;
        let (old, standing) = standing_card(&fold, card)?;
        let drawn = conversations::read(self.conversations, &card.conversation)?.proposals;
        if corrects(&fold, &drawn, card, standing) {
            return Err(Refusal::conflict(format!(
                "{card} is a correction already, and nothing was added to it since: leave it, or \
                 withdraw it"
            )));
        }
        let (changeset, reasons) = correction.of(standing, &old.asked.reasons, chain, building)?;
        changes::events_of(&changeset, chain, building)?;
        let serves = old.asked.price.serves().cloned();
        let (filed, _) = self.carded(
            at,
            &card.conversation,
            changeset,
            reasons,
            serves,
            Some(old),
        )?;
        Ok(ProposalRef {
            conversation: card.conversation.clone(),
            index: filed.index(),
        })
    }

    /// The agent's card, in the place of `old` where there is one. Under the inbox's hold.
    fn carded(
        &self,
        at: Datetime,
        conversation: &ConversationId,
        changeset: Changeset,
        reasons: Reasons,
        serves: Option<TodoRef>,
        old: Option<&inbox::Object>,
    ) -> Result<(Filed, ProposalId), Refusal> {
        file_held(
            self.conversations,
            self.inbox,
            &[],
            at,
            Filing {
                conversation,
                proposer: Proposer::Triage,
                proposal: Proposal::Changes(changeset),
                reasons,
                serves,
                revises: old.map(|old| old.asked.asked.index),
            },
            old.map_or(Card::Own, Card::InPlaceOf),
        )
    }
}

/// The triage agent's card `card`, which nobody has answered.
///
/// # Errors
/// [`Refusal::not_found`] for any other card.
pub fn standing_card<'f>(
    fold: &'f inbox::Fold,
    card: &ProposalRef,
) -> Result<(&'f inbox::Object, &'f Changeset), Refusal> {
    fold.objects()
        .find(|object| object.asked.asked == *card)
        .filter(|object| object.unanswered())
        .and_then(|object| triage_card(object).map(|changeset| (object, changeset)))
        .ok_or_else(|| {
            Refusal::not_found(format!(
                "{card} is no card of the triage agent's that nobody has answered"
            ))
        })
}

/// Whether `card`, which holds `standing`, revises a card without adding an act to it.
fn corrects(
    fold: &inbox::Fold,
    drawn: &[Asking],
    card: &ProposalRef,
    standing: &Changeset,
) -> bool {
    drawn
        .iter()
        .find(|line| line.index == card.index)
        .and_then(|line| line.revises)
        .and_then(|revised| {
            fold.objects().find(|object| {
                object.asked.asked.index == revised
                    && object.asked.asked.conversation == card.conversation
            })
        })
        .and_then(triage_card)
        .is_some_and(|revised| standing.acts().len() <= revised.acts().len())
}

/// `conversation`, one the box keeps for `proposer`'s cards, opened under `title` unless it is
/// already.
pub fn opened(
    conversations: conversations::Conversations<'_>,
    conversation: &ConversationId,
    title: &str,
    proposer: &Proposer,
    at: Datetime,
) -> Result<(), Refusal> {
    let opened = Entry::Opened {
        at,
        title: suzatary_memory::secretary::words::Words::kept(title.to_owned()),
        model: proposer.named(),
        kind: Kind::Review,
    };
    match transcript::start(conversations, conversation, &opened) {
        Ok(()) | Err(StoreError::Taken { .. }) => Ok(()),
        Err(failed) => Err(failed.into()),
    }
}

/// What a triage card asks about.
enum Subject<'p> {
    /// Leaving a sender out of triage.
    Sender(&'p str),
    /// A note that something fails.
    Failure {
        chain: &'p str,
        episode: Episode,
        zone: Zone,
    },
    /// Any other write to a todo.
    Todo {
        changeset: &'p Changeset,
        reasons: &'p Reasons,
    },
}

impl<'p> Subject<'p> {
    fn of(changeset: &'p Changeset, reasons: &'p Reasons, zone: Zone) -> Self {
        match noted(changeset) {
            Some(episode) => Subject::Failure {
                chain: changeset.chain(),
                episode,
                zone,
            },
            None => Subject::Todo { changeset, reasons },
        }
    }

    /// What a refusal tells the model about asking later.
    fn asked_again_when(&self) -> &'static str {
        match self {
            Subject::Sender(_) => "do not propose this sender again",
            Subject::Failure { .. } => {
                "a failure is noted again only when it was mended and began again after that \
                 card was filed, as `failing_since` says"
            }
            Subject::Todo { .. } => {
                "the same request, whatever its price, is filed again only on a source that \
                 card did not rest on"
            }
        }
    }
}

/// The failure a changeset adds a todo about.
fn noted(changeset: &Changeset) -> Option<Episode> {
    changeset.acts().iter().find_map(|act| {
        let TodoAct::Add(addition) = act else {
            return None;
        };
        Episode::of(&addition.todo)
    })
}

/// What the inbox already says about a subject.
enum Said<'f> {
    /// A waiting card already asks this: nothing is filed.
    Waits(&'f inbox::Object),
    /// An open card about the same todo, which other acts join.
    Joins(&'f inbox::Object),
    /// The card whose answer stands.
    Answered(&'f inbox::Object),
    Nothing,
}

/// Filing on a subject, as a function of the subject, the cards and the lines they are `drawn`
/// on: a card that already asks wins over an answer, and an answer over a join.
fn said<'f>(fold: &'f inbox::Fold, drawn: &[Asking], subject: &Subject<'_>) -> Said<'f> {
    let (mut joins, mut answered) = (None, None);
    for object in fold
        .objects()
        .filter(|object| object.asked.proposer == Proposer::Triage)
    {
        let Some(reached) = standing_for(fold, drawn, object) else {
            continue;
        };
        let (Reached::Own(last) | Reached::Replacement(last)) = reached;
        // A card whose tap failed still waits to be tapped, but takes no new act: it is the owner's.
        let open = match subject {
            Subject::Sender(_) | Subject::Failure { .. } => last.reading.open(),
            Subject::Todo { .. } => matches!(last.reading, Reading::Standing),
        };
        let held = if open {
            Said::Waits(last)
        } else {
            Said::Answered(last)
        };
        let says = match subject {
            Subject::Sender(sender) => matches!(
                &object.asked.proposal,
                Proposal::Act(Act::Noise { sender: asked, .. }) if asked == sender
            )
            .then_some(held),
            Subject::Failure {
                chain,
                episode,
                zone,
            } => triage_card(object)
                .filter(|card| card.chain() == *chain)
                .and_then(noted)
                .is_some_and(|asked| {
                    let on = zone.day(prodrome_data::instant::instant_of(object.at));
                    episode.same_run(&asked, on)
                })
                .then_some(held),
            Subject::Todo { changeset, reasons } => triage_card(object).and_then(|card| {
                match reached {
                    // Only the card itself, or its revision, takes another write to its todo.
                    Reached::Own(_) if open => {
                        (first_todo(card) == first_todo(changeset)).then(|| {
                            if unasked(fold, drawn, last, changeset, reasons).is_empty() {
                                held
                            } else if last.unanswered() {
                                Said::Joins(last)
                            } else {
                                Said::Nothing
                            }
                        })
                    }
                    Reached::Own(_) | Reached::Replacement(_) => {
                        (asks_for(card, changeset) && rests_on(object, reasons)).then_some(held)
                    }
                }
            }),
        };
        match says {
            Some(Said::Waits(card)) => return Said::Waits(card),
            Some(Said::Joins(card)) => joins = joins.or(Some(card)),
            Some(Said::Answered(card)) => answered = Some(card),
            Some(Said::Nothing) | None => {}
        }
    }
    answered
        .map(Said::Answered)
        .or(joins.map(Said::Joins))
        .unwrap_or(Said::Nothing)
}

/// The card whose reading answers for another.
#[derive(Clone, Copy)]
enum Reached<'f> {
    /// The card itself, or the one that revised it: its acts, or what a correction made of them.
    Own(&'f inbox::Object),
    /// A card the secretary put in its place, about whatever that one is about.
    Replacement(&'f inbox::Object),
}

/// Follows `object` to the card that revised or replaced it. None for a superseded card no line
/// revises. Two cards replaced by each other end at an answered one.
fn standing_for<'f>(
    fold: &'f inbox::Fold,
    drawn: &[Asking],
    object: &'f inbox::Object,
) -> Option<Reached<'f>> {
    let drawn_as = |card: &ProposalRef| fold.objects().find(|other| other.asked.asked == *card);
    let next = |reached: &Reached<'f>| {
        let (Reached::Own(card) | Reached::Replacement(card)) = *reached;
        match withdrawal(&card.reading)? {
            Withdrawal::Replaced { by } => drawn_as(by).map(Reached::Replacement),
            Withdrawal::WrittenAgain { by } => fold.get(by).map(|new| match reached {
                Reached::Own(_) => Reached::Own(new),
                Reached::Replacement(_) => Reached::Replacement(new),
            }),
            Withdrawal::Superseded => {
                let old = &card.asked.asked;
                let revision = drawn.iter().find(|line| line.revises == Some(old.index))?;
                let new = drawn_as(&ProposalRef {
                    conversation: old.conversation.clone(),
                    index: revision.index,
                })?;
                Some(match reached {
                    Reached::Own(_) => Reached::Own(new),
                    Reached::Replacement(_) => Reached::Replacement(new),
                })
            }
            Withdrawal::NoLongerNeeded { .. } | Withdrawal::DoneElsewhere { .. } => None,
        }
    };
    std::iter::successors(Some(Reached::Own(object)), next)
        .take(fold.objects().count())
        .last()
        .filter(|reached| {
            let (Reached::Own(last) | Reached::Replacement(last)) = *reached;
            withdrawal(&last.reading) != Some(&Withdrawal::Superseded)
        })
}

fn withdrawal(reading: &Reading) -> Option<&Withdrawal> {
    match &reading.shown()?.response {
        Responded::Withdrawn(withdrawal) => Some(withdrawal),
        Responded::Tried { .. }
        | Responded::Done(_)
        | Responded::Checked(_)
        | Responded::Dismissed { .. }
        | Responded::Looked(_) => None,
    }
}

fn first_todo(changeset: &Changeset) -> Option<(&str, &str)> {
    changeset
        .acts()
        .first()
        .map(|act| (changeset.chain(), act.todo()))
}

/// The changeset of `object` when it is a card the triage agent filed, in any reading.
#[must_use]
pub fn triage_card(object: &inbox::Object) -> Option<&Changeset> {
    match &object.asked.proposal {
        Proposal::Changes(changeset) if object.asked.proposer == Proposer::Triage => {
            Some(changeset)
        }
        Proposal::Changes(_)
        | Proposal::Email(_)
        | Proposal::Forward(_)
        | Proposal::Act(_)
        | Proposal::Remember { .. }
        | Proposal::Decide(_) => None,
    }
}

fn asked_by(card: &Changeset, act: &TodoAct) -> bool {
    card.acts()
        .iter()
        .any(|asked| asked.request() == act.request())
}

fn asks_for(card: &Changeset, changeset: &Changeset) -> bool {
    card.chain() == changeset.chain() && changeset.acts().iter().all(|act| asked_by(card, act))
}

/// Whether `card` rested on every source of `reasons`.
fn rests_on(card: &inbox::Object, reasons: &Reasons) -> bool {
    let sources = card.asked.reasons.sources();
    reasons
        .sources()
        .iter()
        .all(|source| sources.contains(source))
}

/// The acts of `changeset` that are new to the open card `open`: it does not ask for them, and no
/// card it revises asked for them on all of these sources. So an act that a correction put right
/// comes back only on a source that the card which asked for it did not rest on.
fn unasked<'c>(
    fold: &inbox::Fold,
    drawn: &[Asking],
    open: &inbox::Object,
    changeset: &'c Changeset,
    reasons: &Reasons,
) -> Vec<&'c TodoAct> {
    let asked: Vec<&Changeset> = fold
        .objects()
        .filter(|card| card.id == open.id || rests_on(card, reasons))
        .filter(|card| {
            matches!(standing_for(fold, drawn, card), Some(Reached::Own(last)) if last.id == open.id)
        })
        .filter_map(triage_card)
        .collect();
    changeset
        .acts()
        .iter()
        .filter(|act| !asked.iter().any(|card| asked_by(card, act)))
        .collect()
}

/// The open card `object`, which holds `standing`, with the acts of `changeset` that are new to it
/// after its own, so that they decide at the tap.
fn joined(
    fold: &inbox::Fold,
    drawn: &[Asking],
    object: &inbox::Object,
    standing: &Changeset,
    changeset: &Changeset,
    reasons: &Reasons,
) -> Result<(Changeset, Reasons), Refusal> {
    let acts = standing
        .acts()
        .iter()
        .chain(unasked(fold, drawn, object, changeset, reasons))
        .cloned()
        .collect();
    let joined = Changeset::new(standing.chain(), acts)
        .map_err(|failed| Refusal::internal(failed.to_string()))?;
    let had = object.asked.reasons.sources();
    let sources = had
        .iter()
        .chain(
            reasons
                .sources()
                .iter()
                .filter(|source| !had.contains(source)),
        )
        .cloned()
        .collect();
    let why = format!("{}\n{}", object.asked.reasons.why(), reasons.why());
    let reasons =
        Reasons::new(why, sources).map_err(|failed| Refusal::internal(failed.to_string()))?;
    Ok((joined, reasons))
}

/// A card's state as a refusal says it, never its recorded words, which can hold a server's
/// reply (`taint`).
fn phase_said(reading: &Reading) -> String {
    serde_json::to_value(crate::secretary::readings::state(reading).0)
        .ok()
        .and_then(|state| state.as_str().map(str::to_owned))
        .unwrap_or_default()
}
