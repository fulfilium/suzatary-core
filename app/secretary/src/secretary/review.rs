//! The secretary reviews the triage agent's open cards: it may withdraw a card or correct
//! it and never performs one, which is the owner's tap alone, and a failed review leaves every
//! card open. A hold is derived from what is still open when the round ends.

use super::Bound;
use super::daily::{Run, begin, daily_round};
use super::surface::{SecretaryVerb, Subset};
use super::verbs::{answered, listed, standing};
use crate::secretary::Secretary;
use suzatary_base::conversation_id::{ConversationId, Daily};
use suzatary_base::refusal::{Refusal, shown};
use suzatary_base::zone::Zone;
use suzatary_cards::notify::Push;
use suzatary_connect::deployment::Deployment;
use suzatary_connect::settings::Settables;
use suzatary_conversations::nonempty::NonEmpty;
use suzatary_conversations::secretary::found::{Found, Unreadable};
use suzatary_conversations::secretary::model::Turn;
use suzatary_conversations::secretary::store::{Decision, Entry, Outcome, Review, Stored};
use suzatary_conversations::secretary::verb_name::Effect;
use suzatary_inbox::secretary::inbox::{self, Object};
use suzatary_inbox::secretary::turn::Turn as Waits;
use suzatary_lines::secretary::conversations::Conversations;
use suzatary_lines::secretary::spoken::Spoken;
use suzatary_lines::secretary::spoken::{asked_by_the_box, noted};
use suzatary_lines::secretary::{conversations, transcript};
use suzatary_memory::secretary::words::Words;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pass {
    /// No card stood, so no conversation was read.
    Nothing,
    /// A card stood: the unreadable conversations were named, then the cards reviewed.
    Cards(Box<Noticed<Result<Run<Reviewed>, Refusal>>>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Noticed<T> {
    /// The push to page with when today's set of unreadable conversations is new, or why they
    /// could not be listed.
    pub unreadable: Result<Option<Push>, Refusal>,
    pub run: T,
}

/// `run`, after naming in today's review every conversation that does not read
/// ([`note_unreadable`]), so the name is said before the round can fail.
pub(crate) fn noticed<T>(caps: &Secretary<'_>, zone: Zone, run: impl FnOnce() -> T) -> Noticed<T> {
    let unreadable = note_unreadable(caps, zone);
    Noticed {
        unreadable,
        run: run(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reviewed {
    pub stored: Stored,
    pub rounds: usize,
    /// The lines this review wrote, in order, each with the reason: a card withdrawn, or a card
    /// left standing, corrected or as it was.
    pub decided: Vec<Review>,
    pub standing: usize,
}

impl Reviewed {
    #[must_use]
    pub fn with(&self, outcome: Outcome) -> Vec<&Review> {
        self.decided
            .iter()
            .filter(|review| review.decision.outcome() == outcome)
            .collect()
    }
}

/// The question the review asks, as a person turn; the rule itself stays in `SECRETARY.md`.
const ASK: &str = "Review the cards below. A card with `refused` is one I said yes to and the \
                   box did not take: write it again with triage_correct so that it is the same \
                   change, or say with triage_withdraw, in plain words, why it cannot be done and \
                   what I can do instead. The others are the triage agent's open cards. Withdraw duplicates and noise \
                   with triage_withdraw, naming the card and WHY. When a card should stand \
                   but says something wrong, and its sources or my todos settle what is right, \
                   correct it with triage_correct. A question only I can answer stays on its \
                   card. Leave every other card for my tap, per \"Reviewing the agent's cards\" \
                   in your brief. Then tell me, in a few sentences, what you withdrew, what you \
                   corrected, and what you left for me and why. When in doubt, leave it.";

/// What a card the box refused tells its person when a whole round left it as it was.
const UNMADE: &str = "This could not be done, and the secretary found no other way to write it.";
const INSTEAD: &str = "Say in a reply what you would like to happen, or dismiss it.";

const UNSPOKEN: &str = "The secretary left this standing and did not say why.";

/// What a review round may call: the reads, and the two verbs that settle a triage card. Its
/// turn holds the cards' words, which came out of mail anyone can send, so it holds no verb that
/// writes to a chain, remembers, sends or files a card of its own: whatever a card says, the round
/// can withdraw it, or have it say what the agent could have filed on the same todo. A card the box
/// refused it can write again or hand back: who a mail goes to is no field of the rewriting, and a
/// yes holds for the same change alone ([`suzatary_inbox::secretary::sameness`]).
pub(crate) const SURFACE: Subset = Subset {
    allows: |verb| {
        verb.class().powers().effect == Effect::Reads
            || matches!(
                verb,
                SecretaryVerb::TriageWithdraw | SecretaryVerb::TriageCorrect
            )
    },
    refuses: |called, listed| {
        Refusal::not_found(format!(
            "the review may not call {} — its verbs are {listed}",
            shown(called)
        ))
    },
};

/// One review pass; when no card stands, it reads no conversation and asks no model, and the seed
/// (`triage_cards`' own answer as a `Turn::Tool`) spends no rounds.
pub fn pass(
    caps: &Secretary<'_>,
    deployment: &Deployment,
    settables: &Settables,
    chains: &[Bound<'_>],
    system: &str,
) -> Result<Pass, Refusal> {
    Ok(match NonEmpty::of(standing(caps.inbox)?) {
        None => Pass::Nothing,
        Some(cards) => Pass::Cards(Box::new(noticed(caps, deployment.zone, || {
            review(caps, &cards, deployment, settables, chains, system)
        }))),
    })
}

/// Review `cards` in one round, then write a `held` line for each card still open; nothing
/// while the model is under a limit, and nothing when today's round already holds every card.
fn review(
    caps: &Secretary<'_>,
    cards: &NonEmpty<Object>,
    deployment: &Deployment,
    settables: &Settables,
    chains: &[Bound<'_>],
    system: &str,
) -> Result<Run<Reviewed>, Refusal> {
    let round = match begin(caps, deployment.zone, Daily::Review)? {
        Run::Done(round) => round,
        Run::Paused(limited) => return Ok(Run::Paused(limited)),
    };
    let id = round.id.clone();
    let opened = round.open(caps)?;
    let known = held(&opened);
    if cards.as_slice().iter().all(|card| {
        card.turn() != Waits::Secretary && known.contains(&card.asked.asked.to_string())
    }) {
        // Every card was held earlier today and none is new, so the model has nothing to decide.
        return Ok(Run::Done(Reviewed {
            stored: opened,
            rounds: 0,
            decided: Vec::new(),
            standing: cards.as_slice().len(),
        }));
    }
    let already = opened.reviews.len();

    transcript::push(
        caps.conversations,
        &id,
        &asked_by_the_box(
            caps.clock.now(),
            Daily::Review.into(),
            ASK.to_owned(),
            Vec::new(),
        ),
    )?;
    transcript::push(
        caps.conversations,
        &id,
        &Entry::Said {
            at: caps.clock.now(),
            turn: Spoken::tool(
                SecretaryVerb::TriageCards.into(),
                serde_json::to_string_pretty(&answered(&listed(chains, deployment)?))
                    .unwrap_or_else(|failed| format!("(the cards did not serialise: {failed})")),
                suzatary_conversations::secretary::outcome::Outcome::Answered,
                Vec::new(),
            ),
            by: None,
        },
    )
    .map_err(|failed| Refusal::internal(failed.to_string()))?;

    // A review that could not run is written down, so an unsettled Inbox is distinguishable from a
    // settled one.
    let halt = suzatary_conversations::secretary::model::Halt::new();
    let quiet = crate::conversation::round::Sink::quiet(&halt);
    let answered = match super::answer(
        caps,
        || -> suzatary_conversations::secretary::model::Pick<'_> { Box::new(caps.model) },
        deployment,
        settables,
        chains,
        &id,
        system,
        &SURFACE,
        &quiet,
        suzatary_lines::secretary::transcript::Retry::Allowed,
        super::Holder::Alone,
    )
    .and_then(|answered| {
        answered
            .as_ref()
            .map_or(Ok(()), |answered| answered.ending.ran())
            .map(|()| answered)
    }) {
        Ok(answered) => answered,
        Err(refusal) => {
            // Best effort: the refusal below is the failure the caller prints.
            let _ = transcript::push(
                caps.conversations,
                &id,
                &Entry::ReviewFailed {
                    at: caps.clock.now(),
                    reason: Words::kept(refusal.message().to_owned()),
                    standing: standing(caps.inbox).map_or(0, |open| open.len()),
                },
            );
            return Err(refusal);
        }
    };
    // No round ran only when nothing waited, so every card is held.
    let (after, rounds) = match answered {
        Some(answered) => (answered.stored, answered.rounds),
        None => (conversations::read(caps.conversations, &id)?, 0),
    };
    let standing = hold_the_rest(caps, &id, &after, cards)?;

    let stored = conversations::read(caps.conversations, &id)?;
    Ok(Run::Done(Reviewed {
        decided: stored.reviews[already.min(stored.reviews.len())..].to_vec(),
        rounds,
        stored,
        standing,
    }))
}

/// Name in today's review every conversation that does not read, paging only when this pass is
/// the first today to see that set; a set that stays unreadable is named again each day.
fn note_unreadable(caps: &Secretary<'_>, zone: Zone) -> Result<Option<Push>, Refusal> {
    let unreadable = every(caps.conversations)?.unreadable;
    let Some(count) = std::num::NonZeroUsize::new(unreadable.len()) else {
        return Ok(None);
    };
    let round = daily_round(caps, zone, Daily::Review)?;
    let id = round.id.clone();
    let stored = round.open(caps)?;
    let text = format!(
        "{} the box cannot read, so their reviews are left out of the rest: {}",
        if count.get() == 1 {
            "One conversation".to_owned()
        } else {
            format!("{count} conversations")
        },
        unreadable
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ")
    );
    let said = stored
        .turns
        .iter()
        .any(|said| matches!(&said.turn, Turn::Act { text: noted, .. } if *noted == text));
    if said {
        return Ok(None);
    }
    transcript::push(
        caps.conversations,
        &id,
        &noted(caps.clock.now(), text, Vec::new()),
    )?;
    Ok(Some(Push::Unreadable {
        conversations: count,
        round: id,
    }))
}

/// Write down what is still open, one line per card per day, with the secretary's own words as
/// the reason. A refused card among `cards`, which the round was shown, goes back to its person,
/// so none waits for a second round.
fn hold_the_rest(
    caps: &Secretary<'_>,
    id: &ConversationId,
    answered: &Stored,
    cards: &NonEmpty<Object>,
) -> Result<usize, Refusal> {
    for card in cards.as_slice() {
        if card.turn() == Waits::Secretary {
            inbox::tell(
                caps.inbox,
                &card.id,
                &transcript::writer(),
                caps.clock.now(),
                UNMADE,
                INSTEAD,
            )?;
        }
    }
    let why = said(answered);
    let known = held(answered);
    let held = standing(caps.inbox)?;
    for card in &held {
        if !known.contains(&card.asked.asked.to_string()) {
            decided(caps, id, card, Decision::Held, &why)?;
        }
    }
    Ok(held.len())
}

/// Write down in the review `id` what it decided about `card`, and why.
pub(crate) fn decided(
    caps: &Secretary<'_>,
    id: &ConversationId,
    card: &Object,
    decision: Decision,
    why: &str,
) -> Result<(), Refusal> {
    transcript::push(
        caps.conversations,
        id,
        &Entry::Reviewed {
            at: caps.clock.now(),
            chain: card.asked.proposal.chain().unwrap_or_default().to_owned(),
            batch: card.asked.asked.to_string(),
            decision,
            why: Words::kept(why.to_owned()),
        },
    )
    .map_err(Refusal::from)
}

fn held(round: &Stored) -> std::collections::BTreeSet<String> {
    round
        .reviews
        .iter()
        .filter(|review| review.decision == Decision::Held)
        .map(|review| review.batch.clone())
        .collect()
}

/// The last thing the model said, as prose, since the Inbox shows a hold's reason as text.
fn said(stored: &Stored) -> String {
    stored
        .turns
        .iter()
        .rev()
        .find_map(|said| match &said.turn {
            Turn::Model { text, .. } => {
                Some(suzatary_base::answer::prose(text)).filter(|words| !words.is_empty())
            }
            _ => None,
        })
        .unwrap_or_else(|| UNSPOKEN.to_owned())
}

pub fn every(conversations: Conversations<'_>) -> Result<Found<Stored>, Refusal> {
    let mut found = Found {
        items: Vec::new(),
        unreadable: Vec::new(),
    };
    for (id, read) in transcript::each(conversations)? {
        match read {
            Ok(read) => found.items.push(read.stored().clone()),
            Err(failed) => found.unreadable.push(Unreadable {
                id,
                why: failed.to_string(),
            }),
        }
    }
    Ok(found)
}

/// Every review line since a day, oldest first.
pub fn reviews(
    conversations: Conversations<'_>,
    since: chrono::NaiveDate,
) -> Result<Found<(ConversationId, Review)>, Refusal> {
    let mut found = every(conversations)?.flat_map(|stored| {
        stored
            .reviews
            .iter()
            .filter(|review| on_or_after(review.at, since))
            .map(|review| (stored.id.clone(), review.clone()))
            .collect::<Vec<_>>()
    });
    found.items.sort_by_key(|(_, dated)| dated.at);
    Ok(found)
}

/// Every review that could not run since a day, oldest first, kept apart from [`reviews`] because
/// these are not decisions.
pub fn failures(
    conversations: Conversations<'_>,
    since: chrono::NaiveDate,
) -> Result<
    Found<(
        ConversationId,
        suzatary_conversations::secretary::store::ReviewFailure,
    )>,
    Refusal,
> {
    let mut found = every(conversations)?.flat_map(|stored| {
        stored
            .failures
            .iter()
            .filter(|failure| on_or_after(failure.at, since))
            .map(|failure| (stored.id.clone(), failure.clone()))
            .collect::<Vec<_>>()
    });
    found.items.sort_by_key(|(_, dated)| dated.at);
    Ok(found)
}

/// How long the review has been down today.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Outage {
    /// Failed passes since the last review that ran; zero when it is up.
    pub consecutive: usize,
    pub standing: usize,
}

impl Outage {
    /// The push to send exactly when this outage reaches `after` passes, so one outage pages once.
    #[must_use]
    pub fn page(self, after: usize) -> Option<Push> {
        let passes = std::num::NonZeroUsize::new(after)?;
        (self.consecutive == after).then_some(Push::ReviewDown {
            standing: self.standing,
            passes,
        })
    }
}

/// Today's [`Outage`]; a store that does not list is an error, never an outage of none.
pub fn outage(
    conversations: Conversations<'_>,
    today: chrono::NaiveDate,
) -> Result<Outage, Refusal> {
    let failed = failures(conversations, today)?.items;
    let ran = reviews(conversations, today)?.items;
    let last_ran = ran.last().map(|(_, review)| review.at);
    let since: Vec<_> = failed
        .iter()
        .filter(|(_, failure)| last_ran.as_ref().is_none_or(|at| &failure.at > at))
        .collect();
    Ok(Outage {
        consecutive: since.len(),
        standing: since.last().map_or(0, |(_, failure)| failure.standing),
    })
}

/// Is this stored instant on or after that day? Parsed rather than sliced, to survive a hand edit.
fn on_or_after(at: suzatary_base::capability::Datetime, since: chrono::NaiveDate) -> bool {
    prodrome_data::instant::instant_of(at).date() >= since
}

#[cfg(test)]
mod tests {
    use super::*;
    use suzatary_conversations::secretary::store::Kind;

    /// A conversation that does not read is a finding that names it, and costs only itself:
    /// every other conversation's reviews, failures and outage read as they did without it.
    #[test]
    fn an_unreadable_conversation_is_named_and_costs_only_itself() {
        let store = suzatary_stores::stores::conversations::InMemory::default();
        let conversations = store.conversations();
        let day = chrono::NaiveDate::from_ymd_opt(2026, 10, 11).expect("a day");
        let at =
            prodrome_data::literal::Datetime::new(2026, 10, 11, 9, 0, 0, 0).expect("an instant");
        let open = |id: &ConversationId| {
            transcript::start(
                conversations,
                id,
                &Entry::Opened {
                    at,
                    title: suzatary_memory::secretary::words::Words::kept("Review".to_owned()),
                    model: "m".to_owned(),
                    kind: Kind::Review,
                },
            )
            .expect("opened");
        };
        let good = ConversationId::daily(Daily::Review, day);
        open(&good);
        transcript::push(
            conversations,
            &good,
            &Entry::Reviewed {
                at,
                chain: "life".to_owned(),
                batch: "a".repeat(64),
                decision: Decision::Held,
                why: suzatary_memory::secretary::words::Words::kept(
                    "it changes a commitment".to_owned(),
                ),
            },
        )
        .expect("written");
        let before = (
            reviews(conversations, day).expect("lists"),
            failures(conversations, day).expect("lists"),
            outage(conversations, day).expect("lists"),
        );
        assert_eq!(before.0.items.len(), 1);
        assert!(before.0.unreadable.is_empty());
        // A rewind to a turn never said does not fold.
        let bad = ConversationId::new("2026-10-11-1").expect("a slug");
        open(&bad);
        transcript::push(
            conversations,
            &bad,
            &Entry::Rewound {
                to: 9,
                at,
                by: "ada".to_owned(),
            },
        )
        .expect("written");
        let after = reviews(conversations, day).expect("lists");
        assert_eq!(after.items, before.0.items, "the rest reads as it did");
        assert_eq!(
            after
                .unreadable
                .iter()
                .map(|one| &one.id)
                .collect::<Vec<_>>(),
            vec![&bad]
        );
        let failed = failures(conversations, day).expect("lists");
        assert_eq!(failed.items, before.1.items);
        assert_eq!(failed.unreadable, after.unreadable);
        assert_eq!(outage(conversations, day).expect("lists"), before.2);
    }
}
