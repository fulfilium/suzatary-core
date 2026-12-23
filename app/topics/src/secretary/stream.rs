//! Every conversation's live rounds as one stream, ordered by the instant of the turn that opened
//! each, filtered by topics.
//!
//! [`choose`] needs no word, and [`stream`] reads only the lines the outline names for each drawn
//! round; a reader holding every line and one holding only those draw the same rows, so the eager
//! and the lazy stream are this one function.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::Hash;

use crate::secretary::readings::{Dress, Place, turn};
use crate::secretary::topics::reading::Reading;
use crate::secretary::topics::topic::Topic;
use crate::wire::topics::{self as wire, Counted};
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::topic_target::Target;
use suzatary_conversations::secretary::model::Turn;
use suzatary_conversations::secretary::store::{Entry, NotAConversation, Said, heading};
use suzatary_inbox::secretary::own_round::OwnRound;
use suzatary_inbox::secretary::stamp::Stamp;
use suzatary_lines::secretary::held_lines::Held;
use suzatary_lines::secretary::outline::{Outline, Round, Rounds, Voices};
use suzatary_lines::secretary::targets;
use suzatary_lines::secretary::targets::MAX_TOPICS;
use suzatary_memory::secretary::copied::Copied;
use suzatary_memory::secretary::words::Words;

/// How many rounds one page holds.
pub const PAGE: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Drawn<'o> {
    pub conversation: &'o ConversationId,
    /// Its outline.
    pub rounds: &'o Rounds,
    pub round: &'o Round,
}

impl Drawn<'_> {
    /// Every line whose words the round reads.
    #[must_use]
    pub fn objects(&self) -> BTreeSet<Hash> {
        self.rounds.objects(self.round)
    }
}

/// The rounds a page draws, oldest first, and how many the filter shows in all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice<'o> {
    pub drawn: Vec<Drawn<'o>>,
    pub total: usize,
}

impl Choice<'_> {
    /// Every line whose words the drawn rounds read: all a reader must hold to draw them.
    #[must_use]
    pub fn objects(&self) -> BTreeSet<Hash> {
        self.drawn.iter().flat_map(Drawn::objects).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unread {
    /// A conversation's lines are none, the first such by id, as the whole store's reading says.
    #[error(transparent)]
    Unfolded(#[from] NotAConversation),
    #[error("a round of {conversation} was chosen and its line {line} was not read")]
    Undrawn {
        conversation: ConversationId,
        line: Hash,
    },
}

/// The newest `pages` pages of the rounds of `outlines` that carry every topic of `chosen`. A
/// round of nothing but the box's own notes ([`Voices::BoxAlone`]) is the line above a card the
/// Inbox draws, so it is not drawn.
///
/// `held` says what `outlines` are of all the store's conversations. [`Counted::SoFar`] requires
/// each to be whole and every one not among them to come before them all in (latest line, id),
/// descending, the order the box sends them in. Only rounds no missing one could stand above are
/// then chosen or counted, so what is drawn is the newest of the whole; [`stream`] says nothing
/// where that leaves none.
pub fn choose<'o>(
    outlines: impl IntoIterator<Item = (&'o ConversationId, &'o Outline)>,
    held: Counted,
    topics: &Reading,
    chosen: &BTreeSet<Topic>,
    pages: usize,
) -> Result<Choice<'o>, &'o NotAConversation> {
    let mut by: BTreeMap<&ConversationId, &Outline> = BTreeMap::new();
    by.extend(outlines);
    let mut shown = Vec::new();
    let mut oldest_held = None;
    for (id, outline) in by {
        let rounds = outline.as_ref()?;
        let last = (rounds.latest(), id);
        oldest_held = Some(oldest_held.map_or(last, |was: (_, _)| was.min(last)));
        for (at, round) in rounds.rounds().iter().enumerate() {
            let target = Target::Round {
                conversation: id.clone(),
                turn: round.opening.turn,
            };
            if round.voices == Voices::Others && topics.shows(chosen, &target) {
                shown.push((round.opening.at, id, round.opening.turn, rounds, at));
            }
        }
    }
    match held {
        Counted::Every => {}
        Counted::SoFar => {
            shown.retain(|one| oldest_held.is_some_and(|held| (one.0, one.1) >= held));
        }
    }
    shown.sort_by(|a, b| (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)));
    let total = shown.len();
    Ok(Choice {
        drawn: shown
            .into_iter()
            .skip(total.saturating_sub(pages.saturating_mul(PAGE)))
            .map(|(_, conversation, _, rounds, at)| Drawn {
                conversation,
                rounds,
                round: &rounds.rounds()[at],
            })
            .collect(),
        total,
    })
}

/// The rounds [`choose`] picks, each drawn from the lines `read` gives and no other line read; a
/// round whose lines do not read as its outline names them is not drawn.
///
/// # Errors
/// [`Unread::Unfolded`] for an outline whose lines are no conversation; [`Unread::Undrawn`] for a
/// line of a drawn round that `read` does not hold.
pub fn stream<'o, L: std::borrow::Borrow<BTreeMap<Hash, Entry>>>(
    outlines: impl IntoIterator<Item = (&'o ConversationId, &'o Outline)>,
    mut read: impl FnMut(&ConversationId, usize, &BTreeSet<Hash>) -> Held<L>,
    held: Counted,
    topics: &Reading,
    chosen: &BTreeSet<Topic>,
    pages: usize,
    dress: &Dress<'_>,
) -> Result<Option<wire::StreamPayload>, Unread> {
    let choice =
        choose(outlines, held, topics, chosen, pages).map_err(|e| Unread::Unfolded(e.clone()))?;
    let mut drawn = Vec::new();
    for round in &choice.drawn {
        let lines = match read(
            round.conversation,
            round.round.opening.turn,
            &round.objects(),
        ) {
            Held::Opened(lines) => lines,
            Held::Unread => continue,
            Held::Lacking(line) => {
                return Err(Unread::Undrawn {
                    conversation: round.conversation.clone(),
                    line,
                });
            }
        };
        if let Some(row) = opened(round, lines.borrow(), topics, dress) {
            drawn.push(row);
        }
    }
    // No round yet of a part is not "no round": the rest may hold one.
    let said = match held {
        Counted::Every => true,
        Counted::SoFar => choice.total > 0,
    };
    Ok(said.then(|| wire::StreamPayload {
        rounds: drawn,
        total: choice.total,
        waiting: Vec::new(),
        refused: Vec::new(),
    }))
}

/// The reader that holds every line of a store, each opened as its conversation opens it
/// (`transcript::opened`): the eager stream, whose rows the lazy one must draw.
pub fn every(
    opened: &BTreeMap<Hash, Entry>,
) -> impl FnMut(&ConversationId, usize, &BTreeSet<Hash>) -> Held<BTreeMap<Hash, Entry>> + '_ {
    |_, _, objects| {
        let mut lines = BTreeMap::new();
        for name in objects {
            match opened.get(name) {
                Some(entry) => lines.insert(*name, entry.clone()),
                None => return Held::Lacking(*name),
            };
        }
        Held::Opened(lines)
    }
}

/// The row of `round` from its lines opened; `None` where a named line says no title or no turn.
fn opened(
    round: &Drawn<'_>,
    lines: &BTreeMap<Hash, Entry>,
    topics: &Reading,
    dress: &Dress<'_>,
) -> Option<wire::StreamRound> {
    let title = lines.get(round.rounds.title())?.title()?;
    let turns: Vec<(usize, Said)> = round
        .round
        .turns
        .iter()
        .map(|(index, line)| Some((*index, Said::of(lines.get(line)?)?)))
        .collect::<Option<_>>()?;
    let (opening, rest) = turns.split_first()?;
    let round = targets::Round {
        conversation: round.conversation,
        opening: (opening.0, &opening.1),
        rest: rest.iter().map(|(index, said)| (*index, said)).collect(),
    };
    Some(row(&title, &round, topics, dress))
}

#[must_use]
pub fn row(
    title: &Words<String>,
    round: &targets::Round<'_>,
    topics: &Reading,
    dress: &Dress<'_>,
) -> wire::StreamRound {
    // A row is drawn from entries, which name no slot.
    let drawn = |(index, said): (usize, &Said)| {
        turn(
            dress.answers,
            said,
            &Copied::NoSlot,
            Place {
                index,
                queued: false,
                attempt: wire::Attempt::Current,
            },
            dress.memory,
        )
    };
    let target = round.target();
    let on = topics.on(&target);
    wire::StreamRound {
        target: target.to_string(),
        conversation: round.conversation.as_str().to_owned(),
        title: heading(title).into_owned(),
        turn: round.opening.0,
        opening: drawn(round.opening),
        asked: asked(round.conversation, round.opening.1),
        answer: round
            .turns()
            .rev()
            .find(|(_, said)| matches!(&said.turn, Turn::Model { text, .. } if !text.is_empty()))
            .map(drawn),
        room: MAX_TOPICS.saturating_sub(on.len()),
        topics: on
            .into_iter()
            .map(|(topic, by)| wire::RoundTopic {
                topic: topic.into(),
                by,
            })
            .collect(),
    }
}

/// Who asked `opening`: the one place the stream decides it. A line without `Stamp::Asking` is read
/// by the rule those lines were drawn by: an unstamped question in the conversation
/// `ConversationId::daily` names is that daily round's.
fn asked(conversation: &ConversationId, opening: &Said) -> wire::RoundAsked {
    let round = match &opening.by {
        Some(Stamp::Asking(round)) => Some(*round),
        None => conversation.daily_round().map(OwnRound::from),
        Some(Stamp::Actor(_) | Stamp::Unconfirmed(_) | Stamp::Box) => None,
    };
    match round {
        Some(round) => wire::RoundAsked::Box {
            title: round.heading().to_owned(),
        },
        None => wire::RoundAsked::Person {},
    }
}
