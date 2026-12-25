//! What the owner asked for behind each card that is still open: their own turns, selected from
//! the conversation and the inbox and stored nowhere, so a later draft is written to the form an
//! earlier turn gave even after the window has left that turn behind.

use std::collections::BTreeSet;

use suzatary_base::reference::{ProposalRef, Reference};
use suzatary_base::topic_target::Target;
use suzatary_inbox::secretary::inbox::{Fold, Object};
use suzatary_inbox::secretary::proposer::Proposer;
use suzatary_inbox::secretary::responded::Responded;
use suzatary_inbox::secretary::stamp::Stamp;

use crate::secretary::model::Turn;
use crate::secretary::queue;
use crate::secretary::store::{Asking, Stored};
use crate::secretary::taint::{self, Taint};

/// How many bytes of the owner's words one open card adds to a call before the older of the words
/// that followed its first request are left out.
pub const ASKED_BYTES: usize = 8_192;

/// The owner's turns behind the open cards that have them in common.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskedFor {
    /// The newest card of each chain that `revises` links.
    pub cards: Vec<ProposalRef>,
    /// The indices of the turns to say, oldest first.
    pub turns: Vec<usize>,
    /// How many of the owner's turns [`ASKED_BYTES`] left out.
    pub left_out: usize,
}

/// For each open card, the owner's live turns from the round that asked for its first draft up to
/// its newest: what they said, and what they did to one of its drafts, such as a no with its
/// reason. A turn in `said`, which the call holds or must not hold, is not selected. Cards with
/// the same turns, such as two drafts for one request, share an entry. An erased turn has no
/// words to select.
#[must_use]
pub fn asked_for(stored: &Stored, inbox: &Fold, said: &BTreeSet<usize>) -> Vec<AskedFor> {
    let revised: BTreeSet<usize> = stored
        .proposals
        .iter()
        .filter_map(|one| one.revises)
        .collect();
    let mut all: Vec<AskedFor> = Vec::new();
    for one in stored
        .proposals
        .iter()
        .filter(|tip| !revised.contains(&tip.index))
        .filter_map(|tip| of_tip(stored, inbox, tip, said))
    {
        match all
            .iter_mut()
            .find(|held| held.turns == one.turns && held.left_out == one.left_out)
        {
            Some(held) => held.cards.extend(one.cards),
            None => all.push(one),
        }
    }
    all
}

/// What an ask of `stored` now would carry: the turns it sends, and those it says beside them.
#[must_use]
pub fn carried(stored: &Stored, inbox: &Fold) -> Taint {
    let said = queue::held(stored)
        .into_iter()
        .map(|(index, _)| index)
        .collect();
    let beside = asked_for(stored, inbox, &said)
        .into_iter()
        .flat_map(|one| one.turns);
    taint::held(stored).join(taint::sent(stored, beside))
}

fn of_tip(stored: &Stored, inbox: &Fold, tip: &Asking, said: &BTreeSet<usize>) -> Option<AskedFor> {
    let card = |index| ProposalRef {
        conversation: stored.id.clone(),
        index,
    };
    if !open(stored, &card(tip.index), inbox.get(&tip.object)?) {
        return None;
    }
    let chain: Vec<&Asking> = std::iter::successors(Some(tip), |one| {
        stored
            .proposals
            .get(one.revises.filter(|old| *old < one.index)?)
    })
    .collect();
    let start = asked_in(stored, inbox.get(&chain.last()?.object)?)?;
    let cards: Vec<Reference> = chain.iter().map(|one| card(one.index).into()).collect();
    let theirs = |index: &usize| {
        let turn = &stored.turns[*index];
        let about = match &turn.turn {
            Turn::Person { .. } => true,
            Turn::Act { references, .. } => references.iter().any(|named| cards.contains(named)),
            Turn::Model { .. } | Turn::Tool { .. } | Turn::Erased { .. } => false,
        };
        about && Stamp::owners(turn.by.as_ref())
    };
    let unsaid: Vec<usize> = (start..tip.after_turn.min(stored.turns.len()))
        .filter(|index| stored.is_live(*index) && !said.contains(index) && theirs(index))
        .collect();
    let (turns, left_out) = within(stored, start, &unsaid);
    (!turns.is_empty()).then(|| AskedFor {
        cards: vec![card(tip.index)],
        turns,
        left_out,
    })
}

/// Whether the card still takes a tap, or the owner's no to it is in the round being answered,
/// which is the round that writes the corrected draft.
fn open(stored: &Stored, card: &ProposalRef, object: &Object) -> bool {
    let refused = matches!(
        object.reading.shown().map(|answer| &answer.response),
        Some(Responded::Dismissed { .. })
    );
    let named = Reference::from(card.clone());
    object.reading.performs()
        || refused
            && queue::delta(stored).iter().any(|(_, said)| {
                matches!(&said.turn, Turn::Act { references, .. } if references.contains(&named))
            })
}

/// The turn the box cited when it filed `object` from a round of this conversation.
fn asked_in(stored: &Stored, object: &Object) -> Option<usize> {
    if object.asked.proposer != Proposer::Secretary {
        return None;
    }
    match object.asked.reasons.sources().first()? {
        Reference::Target(Target::Round { conversation, turn }) if *conversation == stored.id => {
            Some(*turn)
        }
        _ => None,
    }
}

/// `unsaid` within [`ASKED_BYTES`], and how many that leaves out: the first request at `start` is
/// kept whatever it weighs, then the newest of the rest, so the oldest of the rest go first.
fn within(stored: &Stored, start: usize, unsaid: &[usize]) -> (Vec<usize>, usize) {
    let weigh = |index: usize| words(&stored.turns[index].turn).map_or(0, str::len);
    let mut spent: usize = unsaid
        .iter()
        .filter(|index| **index == start)
        .map(|i| weigh(*i))
        .sum();
    let mut kept: Vec<usize> = unsaid
        .iter()
        .rev()
        .filter(|index| **index != start)
        .take_while(|index| {
            spent += weigh(**index);
            spent <= ASKED_BYTES
        })
        .copied()
        .collect();
    kept.extend(unsaid.iter().filter(|index| **index == start));
    kept.reverse();
    let left_out = unsaid.len() - kept.len();
    (kept, left_out)
}

/// What a call says of a turn here: the words the owner typed, and none of a file beside them.
fn words(turn: &Turn) -> Option<&str> {
    match turn {
        Turn::Person { text, .. } | Turn::Act { text, .. } => Some(text),
        Turn::Model { .. } | Turn::Tool { .. } | Turn::Erased { .. } => None,
    }
}

/// `asked` as a call says it, each turn's words as the conversation holds them; `None` for none.
#[must_use]
pub fn told(stored: &Stored, asked: &[AskedFor]) -> Option<String> {
    let cards: Vec<String> = asked
        .iter()
        .map(|one| {
            let left_out = (one.left_out > 0)
                .then(|| format!("({} of their turns are left out for length)", one.left_out));
            let turns = one
                .turns
                .iter()
                .filter_map(|index| words(&stored.turns[*index].turn))
                .map(|text| format!("- {}", text.replace('\n', "\n  ")));
            let names: Vec<String> = one.cards.iter().map(ToString::to_string).collect();
            std::iter::once(names.join(", "))
                .chain(left_out)
                .chain(turns)
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect();
    (!cards.is_empty()).then(|| {
        format!(
            "THE OWNER'S OWN WORDS behind each draft still open, word for word, from the request \
             for it up to its newest version (`reference` reads a draft):\n\n{}",
            cards.join("\n\n")
        )
    })
}
