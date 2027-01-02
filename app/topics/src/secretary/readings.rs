//! Pure readings of the inbox and the conversations, shared by the box's routes and the tab's
//! module; anything beyond the two stores comes in as a [`Dress`].

use suzatary_held::held_value::Handle;
use suzatary_inbox::secretary::calendar_insert::CalendarInsert;
use suzatary_inbox::secretary::slot_consent::SlotConsent;
use suzatary_inbox::secretary::stamp::Stamp;
use suzatary_signatures::chain_set::ChainSet;

use crate::secretary::answers::{AnswerError, Answers};
use crate::wire::topics as wire;
use suzatary_base::answer::Renderable;
use suzatary_base::capability::Datetime;
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::reference::{ProposalRef, Reference};
use suzatary_base::refusal::{Answered, Refusal};
use suzatary_connect::connect::Connection;
use suzatary_connect::connect::RoutineId;
use suzatary_connect::connect::Table;
use suzatary_conversations::secretary::about;
use suzatary_conversations::secretary::model::Turn;
use suzatary_conversations::secretary::store::{
    AnswerState, Lines, NotAConversation, Said, Standing, Stored, heading,
};
use suzatary_conversations::secretary::turn_shape::TurnShape;
use suzatary_held::secretary::attached;
use suzatary_held::secretary::attachment_source::AttachmentSource;
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::card;
use suzatary_inbox::secretary::changes::{Changeset, Shown};
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::inbox_reading::{Reading, Words};
use suzatary_inbox::secretary::proposal::{Forward, Proposal, Remembering, Style};
use suzatary_inbox::secretary::responded::{Done, Responded, Tried, Withdrawal};
use suzatary_inbox::secretary::stamp::stamp;
use suzatary_inbox::wire::inbox::{
    Cached, Card, CardFile, CodingFile, CodingSession, FileFrom, HeldFrom, HeldIn, ProposedAct,
    RememberWords, ReplacedFact, WebLook,
};
use suzatary_lines::secretary::outline::Rounds;
use suzatary_lines::secretary::row::{self, Row};
use suzatary_lines::secretary::transcript::Transcript;
use suzatary_memory::secretary::copied::Copied;
use suzatary_memory::secretary::line_words::LineWords;
use suzatary_memory::secretary::memory;
use suzatary_memory::secretary::memory::Fact;
use suzatary_memory::secretary::salted_text::TextName;
use suzatary_memory::secretary::words;
use suzatary_services::plugin::Release;
use suzatary_services::web::WebRequest;
use suzatary_todo::render::Html;
use suzatary_todo::wire::todo::Fulfillment;

/// At most `limit` turns before `before` (newest when `None`), narrowed to rounds touching `about`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    /// An absolute turn index, clamped to the transcript.
    pub before: Option<usize>,
    /// Already capped.
    pub limit: usize,
    pub about: Option<Reference>,
}

impl Window {
    #[must_use]
    pub fn newest() -> Self {
        Self {
            before: None,
            limit: DEFAULT_TURN_WINDOW,
            about: None,
        }
    }
}

/// In turns.
pub const DEFAULT_TURN_WINDOW: usize = 60;

pub const SEARCH_LIMIT: usize = 50;

/// What a reading takes from beyond the two stores.
#[derive(Clone, Copy)]
pub struct Dress<'a> {
    pub answers: &'a dyn Answers,
    /// For a receipt's words; `None` reads every receipt as unread.
    pub memory: Option<&'a wire::MemoryPayload>,
    pub draws: &'a dyn Draw,
}

impl Dress<'static> {
    /// Every block as its source, every receipt unread, no changeset drawn.
    pub const BARE: Self = Self {
        answers: &Unrendered,
        memory: None,
        draws: &Undrawn,
    };
}

/// Readings of the todo chains and the instance file, which only the box holds.
pub trait Draw {
    /// The rows, a retired card, or the box's own refusal when an act would no longer build.
    fn shown(&self, changeset: &Changeset) -> Shown;
    /// [`Draw::shown`] of the changes of the triage card a restore names, or why there are none.
    fn withdrawn(&self, card: &ProposalRef) -> Shown;
    /// The routine `[coding]` declares.
    fn routine(&self) -> Option<&RoutineId>;
    /// The secret name of the model's credential.
    fn model(&self) -> Option<&str>;
    /// The origins `plugin` may fetch from now.
    fn origins(&self, plugin: &str) -> Option<Vec<String>>;
    /// The bundles the box's release ships, whose setups word their templates.
    fn release(&self) -> &suzatary_services::plugin::Release;
    /// How the person reaches the app at a terminal.
    fn reach(&self) -> &suzatary_connect::connect::Reach;
    /// In the box's words: a message by sender, subject and date, a file by its source.
    fn source(&self, handle: &Handle) -> String;
}

struct Unrendered;

impl Answers for Unrendered {
    fn block(&self, _: &Renderable, _: &Copied) -> Result<Html, AnswerError> {
        Err(AnswerError("not rendered here".to_owned()))
    }
}

struct Undrawn;

impl Draw for Undrawn {
    fn shown(&self, _: &Changeset) -> Shown {
        Shown::Rows(Vec::new())
    }

    fn withdrawn(&self, _: &ProposalRef) -> Shown {
        Shown::Rows(Vec::new())
    }

    fn routine(&self) -> Option<&RoutineId> {
        None
    }

    fn model(&self) -> Option<&str> {
        None
    }

    fn origins(&self, _: &str) -> Option<Vec<String>> {
        None
    }

    fn release(&self) -> &suzatary_services::plugin::Release {
        suzatary_services::plugin::Release::none()
    }

    fn reach(&self) -> &suzatary_connect::connect::Reach {
        &suzatary_connect::connect::PLAIN
    }

    fn source(&self, _: &Handle) -> String {
        UNREAD_SOURCE.to_owned()
    }
}

/// A settled proposal's draws: its changes are not drawn against the chain, which has moved on.
struct Settled<'d>(&'d dyn Draw);

impl Draw for Settled<'_> {
    fn shown(&self, _: &Changeset) -> Shown {
        Shown::Rows(Vec::new())
    }

    fn withdrawn(&self, _: &ProposalRef) -> Shown {
        Shown::Rows(Vec::new())
    }

    fn routine(&self) -> Option<&RoutineId> {
        self.0.routine()
    }

    fn model(&self) -> Option<&str> {
        self.0.model()
    }

    fn origins(&self, plugin: &str) -> Option<Vec<String>> {
        self.0.origins(plugin)
    }

    fn release(&self) -> &suzatary_services::plugin::Release {
        self.0.release()
    }

    fn reach(&self) -> &suzatary_connect::connect::Reach {
        self.0.reach()
    }

    fn source(&self, handle: &Handle) -> String {
        self.0.source(handle)
    }
}

/// A changeset as a card draws it: its rows, or why it no longer applies, which offers no yes.
fn changes_on_wire(
    shown: Shown,
    drawn: impl FnOnce(Vec<suzatary_inbox::wire::inbox::ProposedObject>, String) -> ProposedAct,
) -> ProposedAct {
    match shown {
        Shown::Rows(changes) => drawn(changes, String::new()),
        Shown::Refused(problem) => drawn(Vec::new(), problem),
    }
}

/// What a card says of a held value's message where the reading reads no mail.
pub const UNREAD_SOURCE: &str = "from a message this reading does not look up";

fn held_in(body: &str, draws: &dyn Draw) -> HeldIn {
    use suzatary_held::held_value::{Reach, Written};
    match Written::parse(body) {
        Ok(written) => HeldIn::Read {
            values: written
                .held()
                .map(|placeholder| HeldFrom {
                    named: placeholder.described(),
                    from: match placeholder.reach() {
                        Reach::Revealable(handle) => draws.source(&handle),
                        Reach::Withheld => {
                            "withheld, from nothing the box can read again".to_owned()
                        }
                    },
                })
                .collect(),
        },
        Err(malformed) => HeldIn::Unreadable {
            why: malformed.to_string(),
        },
    }
}

/// The block named `sha`, earlier attempts included, and the slot of every turn whose words hold
/// it: a render of it copies each, so an erasure of any one forgets it. The page asks by name,
/// never by text. Only the first turn's words, and those of turns whose text holds the block's
/// source, are split.
#[must_use]
pub fn block_named(read: &Transcript, sha: &str) -> Option<(String, Copied)> {
    let holds = |text: &str| {
        suzatary_base::answer::blocks(text)
            .into_iter()
            .find(|block| suzatary_base::answer::sha(&block.source) == sha)
    };
    let turns = &read.stored().turns;
    let (first, source) = turns
        .iter()
        .enumerate()
        .find_map(|(index, said)| Some((index, holds(model_text(said)?)?.source)))?;
    let also = turns
        .iter()
        .enumerate()
        .skip(first + 1)
        .filter(|(_, said)| {
            model_text(said).is_some_and(|text| text.contains(&source) && holds(text).is_some())
        });
    let slots = read.prose(std::iter::once(first).chain(also.map(|(index, _)| index)));
    Some((source, slots))
}

/// A model's words in turn `said`, where they are still held.
fn model_text(said: &suzatary_conversations::secretary::store::Said) -> Option<&str> {
    match &said.turn {
        Turn::Model { text, .. } => Some(text),
        Turn::Erased { words, .. } => match words.first()? {
            words::Words::Kept { kept } => match kept {
                LineWords::Model { text } => Some(text),
                LineWords::Person { .. }
                | LineWords::Args { .. }
                | LineWords::Tool { .. }
                | LineWords::Act { .. }
                | LineWords::Title { .. }
                | LineWords::Why { .. }
                | LineWords::Reason { .. }
                | LineWords::Report { .. }
                | LineWords::Dropped { .. } => None,
            },
            words::Words::Gone { .. } => None,
        },
        Turn::Person { .. } | Turn::Tool { .. } | Turn::Act { .. } => None,
    }
}

/// Newest first, each row read from its whole conversation. No route serves it and no device reads
/// it: it is the list [`listed`] equals wherever a row's words are held, the oracle of the laws
/// (`app/api/tests/listed.rs`) and of the web vectors.
#[must_use]
pub fn conversations<S: std::borrow::Borrow<Stored>>(
    stored: &[S],
    inbox: &inbox::Fold,
) -> wire::ConversationsPayload {
    wire::ConversationsPayload {
        conversations: stored.iter().map(|one| row(one.borrow(), inbox)).collect(),
    }
}

/// A remember card's words, looked up by name in `memory`.
#[must_use]
pub fn words(text: &TextName, memory: Option<&wire::MemoryPayload>) -> Words {
    match memory {
        None => Words::Unread,
        Some(memory) => Words::of(
            memory
                .cards
                .iter()
                .find(|kept| kept.text == text.as_str())
                .and_then(|kept| Fact::new(kept.fact.as_str()).ok()),
        ),
    }
}

/// Every proposal, oldest first, said as read at `now`.
#[must_use]
pub fn inbox(
    fold: &inbox::Fold,
    now: Datetime,
    memory: Option<&wire::MemoryPayload>,
) -> wire::InboxProposalsPayload {
    let mut proposals: Vec<(Datetime, wire::InboxProposal)> = fold
        .objects()
        .map(|object| (object.at, asked_row(object, memory)))
        .collect();
    proposals.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.id.cmp(&b.1.id)));
    wire::InboxProposalsPayload {
        at: stamp(now),
        proposals: proposals.into_iter().map(|(_, row)| row).collect(),
    }
}

fn asked_row(object: &inbox::Object, memory: Option<&wire::MemoryPayload>) -> wire::InboxProposal {
    wire::InboxProposal {
        id: object.id.to_string(),
        asked: object.asked.asked.clone(),
        serves: object.asked.price.serves().cloned(),
        headline: object
            .asked
            .proposal
            .headline(|text| words(text, memory), Release::none()),
        by: object
            .asked
            .proposer
            .on_wire(&object.asked.proposal, &object.asked.asked),
        why: object.asked.reasons.why().to_owned(),
        state: standing(object),
        at: stamp(object.at),
    }
}

/// How `object` stands on the list.
#[must_use]
pub fn standing(object: &inbox::Object) -> wire::InboxState {
    match (&object.reading, object.reading.shown()) {
        (Reading::Unreadable(why), _) => wire::InboxState::Unreadable {
            reason: why.to_string(),
        },
        (_, None) => wire::InboxState::Open {},
        (reading, Some(_)) if reading.open() => wire::InboxState::Open {},
        (_, Some(answer)) => match &answer.response {
            Responded::Dismissed { .. } | Responded::Withdrawn(_) => wire::InboxState::Cancelled {
                at: stamp(answer.at),
            },
            Responded::Tried { .. }
            | Responded::Done(_)
            | Responded::Looked(_)
            | Responded::Checked(_) => wire::InboxState::Completed {
                at: stamp(answer.at),
            },
        },
    }
}

/// A proposal and its price on the box, `null` where the box cannot price it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Priced {
    #[serde(flatten)]
    pub proposal: wire::InboxProposal,
    pub value: Option<Fulfillment>,
}

/// Open proposals, the most urgent first: ascending value, unpriced last, ties by id.
#[must_use]
pub fn waiting(fold: &inbox::Fold, set: &ChainSet<'_>) -> Vec<Priced> {
    let mut open: Vec<Priced> = fold
        .objects()
        .map(|object| (object, asked_row(object, None)))
        .filter(|(_, row)| row.state == wire::InboxState::Open {})
        .map(|(object, proposal)| Priced {
            proposal,
            value: inbox::value(object, set),
        })
        .collect();
    let urgency = |row: &Priced| {
        row.value
            .and_then(Fulfillment::number)
            .unwrap_or(f64::INFINITY)
    };
    open.sort_by(|a, b| {
        urgency(a)
            .total_cmp(&urgency(b))
            .then_with(|| a.proposal.id.cmp(&b.proposal.id))
    });
    open
}

/// The turns of every conversation of `stored` holding `q`, newest first, said as read from
/// those conversations of the `of` a reader knows of, which `counted` says.
///
/// # Errors
/// A blank or over-long `q`.
pub fn search<S: std::borrow::Borrow<Stored>>(
    stored: &[S],
    of: usize,
    counted: wire::Counted,
    q: &str,
) -> Answered<wire::SearchPayload> {
    let needle = suzatary_conversations::secretary::search::Needle::new(q)
        .map_err(|refused| Refusal::bad_request(refused.to_string()))?;
    let hits = suzatary_conversations::secretary::search::search(
        stored,
        &needle,
        suzatary_conversations::secretary::search::LIST_CONTEXT,
        SEARCH_LIMIT,
    );
    Ok(wire::SearchPayload {
        query: q.trim().to_owned(),
        hits,
        searched: stored.len(),
        of,
        counted,
    })
}

/// Whether any round of the conversation touches `about`: the talk about that thing, the
/// rounds `conversation` keeps for that reference and nothing of them.
#[must_use]
pub fn talks(read: &Transcript, about: &Reference) -> bool {
    about::talk(read.stored(), about).contains(&true)
}

/// One window of a conversation; a line the inbox cannot place goes in `unplaced`, never dropped.
/// What is queued and the state are the claims' reading, the same on the box and in a tab.
#[must_use]
pub fn conversation(
    read: &Transcript,
    inbox: &inbox::Fold,
    window: &Window,
    dress: &Dress<'_>,
) -> wire::ConversationPayload {
    let stored = read.stored();
    let lines = stored.lines(inbox);
    let total_turns = stored.turns.len();
    let queued = read.queued();
    let turn_lines = read.turn_lines();
    let spans = about::round_spans(&stored.turns);
    let touched: Vec<bool> = window.about.as_ref().map_or_else(
        || vec![true; spans.len()],
        |reference| about::talk(stored, reference),
    );
    let before = window.before.unwrap_or(total_turns).min(total_turns);
    let (selected, first, total) =
        about_window(&spans, &touched, total_turns, before, window.limit);
    wire::ConversationPayload {
        id: stored.id.as_str().to_owned(),
        title: stored.heading().into_owned(),
        model: stored.model.clone().unwrap_or_default(),
        opened: stamp(stored.opened),
        lines: selected
            .iter()
            .filter_map(|&index| turn_lines.get(index).map(|line| line.to_hex()))
            .collect(),
        turns: selected
            .iter()
            .map(|&index| {
                turn(
                    dress.answers,
                    &stored.turns[index],
                    &read.prose([index]),
                    Place {
                        index,
                        queued: queued.contains(&index),
                        attempt: if stored.is_live(index) {
                            wire::Attempt::Current
                        } else {
                            wire::Attempt::Earlier
                        },
                    },
                    dress.memory,
                )
            })
            .collect(),
        proposals: lines
            .standings()
            .filter(|standing| {
                let card = &standing.asking;
                let made = about::owner(spans.iter().map(|&(start, _)| start), card.after_turn);
                window.about.as_ref().is_none_or(|subject| {
                    about::names(subject, stored, card.index) || made.is_some_and(|n| touched[n])
                })
            })
            .map(|standing| {
                drawn(
                    stored,
                    standing.asking.index,
                    standing,
                    dress.draws,
                    dress.memory,
                )
            })
            .collect(),
        unplaced: unplaced(&lines),
        waiting: Vec::new(),
        state: read.state(),
        first,
        total,
        again: stored
            .rewind(suzatary_conversations::secretary::store::Rewind::Edit)
            .ok(),
    }
}

#[must_use]
pub fn unplaced(
    lines: &suzatary_conversations::secretary::store::Lines,
) -> Vec<wire::UnplacedProposal> {
    lines
        .unplaced()
        .map(|unplaced| wire::UnplacedProposal {
            index: unplaced.asking.index,
            why: unplaced.why,
        })
        .collect()
}

/// The row of a conversation read without its claims, so no answer is being written in it.
fn row(stored: &Stored, fold: &inbox::Fold) -> wire::ConversationRow {
    wire::ConversationRow {
        id: stored.id.as_str().to_owned(),
        kind: stored.kind,
        opened: stamp(stored.opened),
        last_at: stamp(stored.turns.last().map_or(stored.opened, |said| said.at)),
        turns: count(stored.turns.len()),
        answer: AnswerState::Settled,
        words: read_words(&stored.title, &stored.lines(fold), last_line(stored)),
    }
}

/// Every conversation of a replica as [`listed_row`] reads it, by id, or why its lines are no
/// conversation: newest first, where both are held the list [`conversations`] reads.
///
/// # Errors
/// The first conversation, by id, whose lines are no conversation, as [`conversations`] fails.
pub fn listed(
    rows: Vec<Result<wire::ConversationRow, NotAConversation>>,
) -> Result<wire::ConversationsPayload, NotAConversation> {
    let mut conversations = rows.into_iter().collect::<Result<Vec<_>, _>>()?;
    conversations.reverse();
    Ok(wire::ConversationsPayload { conversations })
}

/// Conversation `id`'s row, read from its skeleton's outline and `row`, the few lines its words
/// are read from (`suzatary_lines::secretary::row`), never from the whole conversation.
#[must_use]
pub fn listed_row(
    id: &ConversationId,
    rounds: &Rounds,
    row: Row,
    fold: &inbox::Fold,
) -> wire::ConversationRow {
    let words = match row {
        Row::Read(lines) => read_words(
            &lines.title,
            &Lines::of(&lines.proposals, fold),
            lines
                .last
                .and_then(|said| line_of(&said.turn))
                .unwrap_or_default(),
        ),
        Row::Lacking(lacking) => wire::RowWords::NotHere {
            lines: lacking.len(),
        },
        Row::Unread => wire::RowWords::Unread {},
    };
    wire::ConversationRow {
        id: id.as_str().to_owned(),
        kind: rounds.kind(),
        opened: stamp(rounds.opened()),
        last_at: stamp(row::last_at(rounds)),
        turns: count(rounds.said().len()),
        answer: rounds.answer(),
        words,
    }
}

fn count(turns: usize) -> u32 {
    u32::try_from(turns).unwrap_or(u32::MAX)
}

fn read_words(title: &words::Words<String>, lines: &Lines, last: String) -> wire::RowWords {
    wire::RowWords::Read {
        title: heading(title).into_owned(),
        last,
        standing: lines
            .standings()
            .filter(|standing| standing.object.reading.performs())
            .count(),
        unplaced: unplaced(lines),
    }
}

/// Proposal `index`, with the session its tap started.
pub fn drawn(
    stored: &Stored,
    index: usize,
    standing: &Standing,
    draws: &dyn Draw,
    memory: Option<&wire::MemoryPayload>,
) -> wire::ProposalRow {
    wire::ProposalRow {
        coding: stored.coding.get(&index).map(session_on_wire),
        announced: announced(stored, index, standing),
        ..proposal(index, standing, draws, memory)
    }
}

/// While the act runs, the box's last line pointing at it.
fn announced(stored: &Stored, index: usize, standing: &Standing) -> Option<String> {
    if !standing.object.reading.running() {
        return None;
    }
    let card = Reference::Proposal(ProposalRef {
        conversation: stored.id.clone(),
        index,
    });
    stored
        .live()
        .into_iter()
        .rev()
        .find_map(|(_, said)| match &said.turn {
            Turn::Act { text, references } if references.contains(&card) => Some(text.clone()),
            Turn::Act { .. }
            | Turn::Person { .. }
            | Turn::Model { .. }
            | Turn::Tool { .. }
            | Turn::Erased { .. } => None,
        })
}

fn last_line(stored: &Stored) -> String {
    stored
        .live()
        .into_iter()
        .rev()
        .find_map(|(_, said)| line_of(&said.turn))
        .unwrap_or_default()
}

/// The line of `turn`'s words a list shows, the first 120 characters of its first line with
/// words (of an answer, its first line of prose); none for a turn with no words, or none but
/// blank lines.
fn line_of(turn: &Turn) -> Option<String> {
    use suzatary_conversations::secretary::search::{Side, words};
    fn first(text: &str) -> Option<&str> {
        text.lines().map(str::trim).find(|line| !line.is_empty())
    }
    let line = match words(turn)? {
        (Side::Person, text) => first(text),
        (Side::Answer, text) => {
            crate::secretary::title::typst_prose_line(text).or_else(|| first(text))
        }
    }?;
    Some(suzatary_base::spelling::shorten(line, 120).to_owned())
}

/// `[max(0, before - limit), before)` of a sequence of length `total`.
pub(crate) fn window(total: usize, before: usize, limit: usize) -> (usize, usize) {
    let end = before.min(total);
    let start = end.saturating_sub(limit);
    (start, end)
}

/// Returns `(selected, first or total_turns, paged length)`.
fn about_window(
    spans: &[(usize, usize)],
    touched: &[bool],
    total_turns: usize,
    before: usize,
    limit: usize,
) -> (Vec<usize>, usize, usize) {
    let sequence: Vec<usize> = spans
        .iter()
        .zip(touched.iter())
        .filter(|&(_, &kept)| kept)
        .flat_map(|(&(start, end), _)| start..=end)
        .collect();
    let before_pos = sequence.partition_point(|&index| index < before.min(total_turns));
    let (start_pos, end_pos) = window(sequence.len(), before_pos, limit);
    let selected = sequence[start_pos..end_pos].to_vec();
    let first = selected.first().copied().unwrap_or(total_turns);
    (selected, first, sequence.len())
}

#[derive(Clone, Copy)]
pub struct Place {
    pub(crate) index: usize,
    pub(crate) queued: bool,
    pub(crate) attempt: wire::Attempt,
}

impl Place {
    #[cfg(any(test, feature = "nothing"))]
    #[must_use]
    pub fn at(index: usize) -> Self {
        Self {
            index,
            queued: false,
            attempt: wire::Attempt::Current,
        }
    }
}

/// `copied` names the slot of the turn's prose, which its rendered blocks copy.
pub fn turn<A: Answers + ?Sized>(
    answers: &A,
    said: &Said,
    copied: &Copied,
    place: Place,
    memory: Option<&wire::MemoryPayload>,
) -> wire::TurnRow {
    let Place {
        index,
        queued,
        attempt,
    } = place;
    let row = |text: &str, who: wire::Speaker| wire::TurnRow {
        index,
        text: text.to_owned(),
        at: stamp(said.at),
        attempt,
        gone: None,
        who,
    };
    match &said.turn {
        Turn::Person {
            text,
            references,
            attachments,
        } => row(
            text,
            wire::Speaker::Person {
                references: references.clone(),
                attachments: attachments.iter().map(wire::AttachmentRow::from).collect(),
                queued,
            },
        ),
        Turn::Act { text, references } => row(text, acted_by(said.by.as_ref(), references.clone())),
        Turn::Model { text, .. } => row(
            text,
            wire::Speaker::Model {
                blocks: blocks_of(answers, text, copied),
            },
        ),
        Turn::Tool {
            verb,
            answer,
            outcome,
            files: _,
        } => row(answer, verb_turn(verb, *outcome, memory)),
        Turn::Erased { shape, words } => wire::TurnRow {
            text: suzatary_conversations::secretary::turn_shape::prose(words),
            gone: words
                .first()
                .and_then(words::Words::gone)
                .map(wire::TurnGone::from),
            ..row("", erased(shape, said.by.as_ref(), memory))
        },
    }
}

fn verb_turn(
    verb: &suzatary_conversations::secretary::tool_name::ToolName,
    outcome: suzatary_conversations::secretary::outcome::Outcome,
    memory: Option<&wire::MemoryPayload>,
) -> wire::Speaker {
    use suzatary_conversations::secretary::outcome::Outcome;
    wire::Speaker::Verb {
        verb: verb.to_string(),
        outcome: match outcome {
            Outcome::Answered => wire::VerbOutcome::Answered,
            Outcome::Refused => wire::VerbOutcome::Refused,
            Outcome::Remembered { fact } => wire::VerbOutcome::Remembered {
                receipt: receipt(fact, memory),
            },
        },
    }
}

/// The owner's act only when the gate stamped it so; the box's otherwise.
fn acted_by(
    by: Option<&Stamp>,
    references: Vec<suzatary_base::reference::Reference>,
) -> wire::Speaker {
    match by.and_then(Stamp::actor) {
        Some(actor) => wire::Speaker::Act {
            references,
            by: actor.to_owned(),
        },
        None => wire::Speaker::Box { references },
    }
}

fn erased(
    shape: &TurnShape,
    by: Option<&Stamp>,
    memory: Option<&wire::MemoryPayload>,
) -> wire::Speaker {
    match shape {
        TurnShape::Person { references, .. } => wire::Speaker::Person {
            references: references.clone(),
            attachments: Vec::new(),
            queued: false,
        },
        TurnShape::Model { .. } => wire::Speaker::Model { blocks: Vec::new() },
        TurnShape::Tool { verb, outcome, .. } => verb_turn(verb, *outcome, memory),
        TurnShape::Act { references } => acted_by(by, references.clone()),
    }
}

/// A block the closed world refuses stays its text. The plain words are read from the block as it
/// is drawn, so a copy holds what the person sees and no handle.
pub fn blocks_of<A: Answers + ?Sized>(
    answers: &A,
    text: &str,
    copied: &Copied,
) -> Vec<wire::BlockRow> {
    suzatary_base::answer::blocks(text)
        .into_iter()
        .map(|block| {
            let drawable = suzatary_held::held_value::drawable(&block.source);
            wire::BlockRow {
                drawing: answers.block(&drawable, copied).map_or(
                    wire::BlockDrawing::Source,
                    |html| wire::BlockDrawing::Html {
                        html: html.as_str().to_owned(),
                    },
                ),
                plain: suzatary_base::answer::prose(drawable.as_str()),
                source: block.source,
                kind: block.kind,
            }
        })
        .collect()
}

/// A forgotten fact's receipt says it was forgotten, never what it said.
fn receipt(fact: memory::FactId, memory: Option<&wire::MemoryPayload>) -> wire::Receipt {
    let Some(memory) = memory else {
        return wire::Receipt::Unread { fact };
    };
    match memory.facts.iter().find(|standing| standing.id == fact) {
        Some(standing) => wire::Receipt::Standing {
            fact,
            text: standing.fact.clone(),
        },
        None if memory.forgotten.contains(&fact) => wire::Receipt::Forgotten { fact },
        None => match memory.merged.iter().find(|merge| merge.fact == fact) {
            Some(merge) => wire::Receipt::Merged {
                fact,
                into: merge.into,
            },
            None => wire::Receipt::Unread { fact },
        },
    }
}

fn connect_on_wire(connection: &Connection, draws: &dyn Draw, sentence: String) -> ProposedAct {
    let connection = &connection.worded(draws.release());
    ProposedAct::Connect {
        connection: connection.called(),
        writes: connection.writes(),
        steps: connection
            .steps()
            .iter()
            .map(|step| step.sentence(draws.reach()))
            .collect(),
        reach: match &connection.template().table {
            Table::Link(fragment) | Table::Plugin(fragment, _) => draws
                .origins(fragment.plugin.as_str())
                .unwrap_or_else(|| fragment.origins.iter().map(ToString::to_string).collect()),
            Table::Always | Table::Model | Table::Proton | Table::Folder | Table::Sender => {
                Vec::new()
            }
        },
        sentence,
    }
}

fn disconnect_on_wire(connection: &Connection, draws: &dyn Draw, sentence: String) -> ProposedAct {
    let connection = &connection.worded(draws.release());
    ProposedAct::Disconnect {
        connection: connection.called(),
        writes: connection.writes(),
        forgets: connection
            .secrets()
            .iter()
            .map(|name| suzatary_connect::settings::Help::label(name, draws.release()))
            .collect(),
        cached: match connection.mail_address() {
            Some(_) => Cached::Mail,
            None => Cached::Nothing,
        },
        sentence,
    }
}

fn remember_on_wire(
    words: &Words,
    about: memory::Kind,
    replaces: &memory::Replaces,
    memory: Option<&wire::MemoryPayload>,
) -> ProposedAct {
    use suzatary_memory::secretary::memory::Replaces;
    let into = match replaces {
        Replaces::Nothing => String::new(),
        Replaces::Facts { from: sources } => format!(" in place of {sources}"),
    };
    let (words, sentence) = match words {
        Words::Kept(fact) => (
            RememberWords::Kept {
                fact: fact.as_str().to_owned(),
            },
            format!("Remember{into}, in every conversation from now on: {fact}"),
        ),
        Words::Gone => (
            RememberWords::Gone {},
            "Proposed remembering something since forgotten or dismissed; its words are deleted."
                .to_owned(),
        ),
        Words::Unread => (
            RememberWords::Unread {},
            "Proposed remembering something; its words are not read here.".to_owned(),
        ),
    };
    match replaces {
        Replaces::Nothing => ProposedAct::Remember {
            words,
            about,
            sentence,
        },
        Replaces::Facts { from: sources } => ProposedAct::Consolidate {
            words,
            about,
            replaces: sources
                .ids()
                .iter()
                .map(|&id| ReplacedFact {
                    id,
                    words: match memory {
                        None => RememberWords::Unread {},
                        Some(memory) => memory.facts.iter().find(|row| row.id == id).map_or(
                            RememberWords::Gone {},
                            |row| RememberWords::Kept {
                                fact: row.fact.clone(),
                            },
                        ),
                    },
                })
                .collect(),
            sentence,
        },
    }
}

/// `running` is the card of a running sign-in, whose consent the box serves a path to.
#[expect(clippy::too_many_lines, reason = "one arm per kind of act")]
fn act_on_wire(act: &Act, running: Option<&str>, draws: &dyn Draw) -> ProposedAct {
    let routine = draws.routine();
    match act {
        Act::Consent(SlotConsent { slot, account }) => ProposedAct::consent(
            *slot,
            account.as_str().to_owned(),
            act.sentence(draws.release()),
        ),
        Act::Secret { name, .. } => card::secret_act(name, routine, draws.model(), draws.release()),
        Act::Web { request, rule } => ProposedAct::Web {
            look: match request {
                WebRequest::Search { query } => WebLook::Search {
                    query: query.as_str().to_owned(),
                },
                WebRequest::Fetch { url } => WebLook::Page {
                    url: url.as_str().to_owned(),
                    host: url.host().to_string(),
                    always: rule
                        .as_ref()
                        .map(suzatary_services::web::AllowRule::sentence)
                        .unwrap_or_default(),
                },
            },
            sentence: act.sentence(draws.release()),
        },
        Act::Patch {
            repo,
            visibility,
            base,
            patch,
            message,
        } => ProposedAct::Patch {
            repo: repo.to_string(),
            visibility: *visibility,
            base: base.as_str().to_owned(),
            message: message.clone(),
            files: patch.files(),
            patch: patch.as_str().to_owned(),
            sentence: act.sentence(draws.release()),
        },
        Act::DriveRead { path, size } => ProposedAct::Drive {
            path: path.to_string(),
            name: path.name().unwrap_or("/").to_owned(),
            folder: suzatary_inbox::secretary::acts::folder_of(path).to_string(),
            size: size.map(suzatary_base::spelling::bytes).unwrap_or_default(),
            sentence: act.sentence(draws.release()),
        },
        Act::CodingSession { task } => ProposedAct::CodingSession {
            task: task.as_str().to_owned(),
            sentence: act.sentence(draws.release()),
        },
        Act::Device(enrolment) => ProposedAct::Device {
            actor: enrolment.actor.as_str().to_owned(),
            key: enrolment.key.as_str().to_owned(),
            sentence: act.sentence(draws.release()),
        },
        Act::SignIn { .. } => ProposedAct::SignIn {
            sentence: act.sentence(draws.release()),
        },
        Act::SignInCode { url } => ProposedAct::SignInCode {
            url: url.as_str().to_owned(),
            sentence: act.sentence(draws.release()),
        },
        Act::Noise { sender, message } => ProposedAct::Noise {
            sender: sender.clone(),
            message: message.clone(),
            sentence: act.sentence(draws.release()),
        },
        Act::UnlockStore { .. } => ProposedAct::UnlockStore {
            sentence: act.sentence(draws.release()),
        },
        Act::Connect { connection } => {
            connect_on_wire(connection, draws, act.sentence(draws.release()))
        }
        Act::Disconnect { connection } => {
            disconnect_on_wire(connection, draws, act.sentence(draws.release()))
        }
        Act::Grant { plugin, origin } => ProposedAct::Grant {
            plugin: plugin.to_string(),
            called: suzatary_connect::connect::plugin_called(plugin.as_str(), draws.release()),
            origin: origin.to_string(),
            sentence: act.sentence(draws.release()),
        },
        Act::AuthCode { account, .. } => ProposedAct::AuthCode {
            account: account.to_string(),
            consent: running.map(|card| format!("{}{card}", suzatary_grant::CONSENT)),
            sentence: act.sentence(draws.release()),
        },
        Act::CalendarEvent(CalendarInsert { account, event, .. }) => ProposedAct::CalendarEvent {
            account: account.to_string(),
            event: event.sentence(),
            sentence: act.sentence(draws.release()),
        },
        Act::Erase { .. } => ProposedAct::Erase {
            sentence: act.sentence(draws.release()),
        },
        Act::Retract { .. } => ProposedAct::Retract {
            sentence: act.sentence(draws.release()),
        },
        Act::Afresh { .. } => ProposedAct::Afresh {
            sentence: act.sentence(draws.release()),
        },
        Act::Restore { card } => changes_on_wire(draws.withdrawn(card), |changes, problem| {
            ProposedAct::Restore { changes, problem }
        }),
    }
}

fn card_file(attached: &attached::Attached) -> CardFile {
    CardFile {
        name: attached.name.clone(),
        media: attached.media.clone(),
        size: suzatary_base::spelling::bytes(attached.size),
        sha256: attached.sha256.to_string(),
        from: match &attached.source {
            AttachmentSource::Mail { message, .. } => FileFrom::Mail {
                message: message.clone(),
            },
            AttachmentSource::Drive { path } => FileFrom::Drive {
                path: path.to_string(),
            },
            AttachmentSource::Upload { id } => FileFrom::Upload { id: id.to_string() },
            AttachmentSource::Kept { .. } => FileFrom::Kept {},
            AttachmentSource::Repo { repo, path, at } => FileFrom::Repo {
                repo: repo.to_string(),
                path: path.as_str().to_owned(),
                at: at.as_str().to_owned(),
            },
        },
    }
}

/// A proposal's state and the words beside it.
#[must_use]
pub fn state(reading: &Reading) -> (wire::ProposalState, String) {
    if let Reading::Unreadable(why) = reading {
        return (wire::ProposalState::Unreadable, why.to_string());
    }
    match reading.shown().map(|answer| &answer.response) {
        None => (wire::ProposalState::Standing, String::new()),
        Some(Responded::Tried {
            tried: Tried::NotSent { reason },
            ..
        }) => (wire::ProposalState::Failed, reason.clone()),
        Some(Responded::Tried {
            tried: Tried::Lacks { lacking },
            ..
        }) => (wire::ProposalState::Failed, lacking.sentence()),
        Some(Responded::Tried {
            tried: Tried::Refused { reason },
            ..
        }) => (wire::ProposalState::Refused, reason.clone()),
        Some(Responded::Tried {
            tried: tried @ Tried::Fault { .. },
            ..
        }) => (wire::ProposalState::Fault, tried.said().unwrap_or_default()),
        Some(Responded::Tried {
            tried: tried @ Tried::Told { .. },
            ..
        }) => (wire::ProposalState::Told, tried.said().unwrap_or_default()),
        Some(Responded::Tried {
            tried: Tried::Unfinished { reason, .. },
            ..
        }) => (wire::ProposalState::Unfinished, reason.clone()),
        Some(Responded::Tried {
            tried: Tried::Running { began, expires_at },
            ..
        }) => (
            wire::ProposalState::Started,
            format!("started at {began}, open until {expires_at}"),
        ),
        Some(Responded::Done(Done::Sent { recipients, .. })) => {
            (wire::ProposalState::Sent, recipients.join(", "))
        }
        Some(Responded::Done(Done::Found { reference })) => (
            wire::ProposalState::Sent,
            format!("already sent, found as {reference}"),
        ),
        Some(Responded::Done(Done::Applied { objects, .. })) => (
            wire::ProposalState::Applied,
            if objects.len() == 1 {
                "1 change".to_owned()
            } else {
                format!("{} changes", objects.len())
            },
        ),
        Some(Responded::Done(Done::Acted { what })) => (wire::ProposalState::Acted, what.clone()),
        Some(Responded::Looked(looked)) => (wire::ProposalState::Looked, looked.said().to_owned()),
        Some(Responded::Done(Done::MayHaveGone { reason })) => {
            (wire::ProposalState::Unknown, reason.clone())
        }
        Some(Responded::Checked(check)) => {
            (wire::ProposalState::Checked, check.reason().to_owned())
        }
        Some(Responded::Dismissed { reason }) => (wire::ProposalState::Dismissed, reason.clone()),
        Some(Responded::Withdrawn(
            Withdrawal::Superseded | Withdrawal::Replaced { .. } | Withdrawal::WrittenAgain { .. },
        )) => (wire::ProposalState::Superseded, String::new()),
        Some(Responded::Withdrawn(Withdrawal::NoLongerNeeded { why })) => {
            (wire::ProposalState::Withdrawn, why.clone())
        }
        Some(Responded::Withdrawn(Withdrawal::DoneElsewhere { what })) => {
            (wire::ProposalState::DoneElsewhere, what.clone())
        }
    }
}

/// The original is named in one line; each file it sends opens the original.
fn forward_on_wire(forward: &Forward) -> ProposedAct {
    let original = &forward.message;
    let file = &original.file;
    let opening = || FileFrom::Mail {
        message: file.id.clone(),
    };
    let attachments = match original.style {
        Style::Inline => file
            .parts
            .iter()
            .map(|part| CardFile {
                name: part.name.clone(),
                media: part.media.clone(),
                size: suzatary_base::spelling::bytes(part.size),
                sha256: part.sha256.to_string(),
                from: opening(),
            })
            .collect(),
        Style::Attached => vec![CardFile {
            name: suzatary_inbox::secretary::proposal::EML.to_owned(),
            media: "message/rfc822".to_owned(),
            size: suzatary_base::spelling::bytes(file.size),
            sha256: file.sha256.to_string(),
            from: opening(),
        }],
    };
    ProposedAct::Forward {
        account: forward.account.clone(),
        to: forward.to.clone(),
        cc: forward.cc.clone(),
        subject: forward.subject.clone(),
        note: forward.note.clone(),
        attachments,
        original: [
            Some(original.subject.clone()),
            Some(format!("from {}", original.from)),
            original.date.clone(),
        ]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", "),
        style: original.style,
        held: file
            .held
            .iter()
            .map(suzatary_held::held_value::Held::said)
            .collect(),
    }
}

pub fn proposal(
    index: usize,
    standing: &Standing,
    draws: &dyn Draw,
    memory: Option<&wire::MemoryPayload>,
) -> wire::ProposalRow {
    let settled = Settled(draws);
    let draws: &dyn Draw = if standing.object.reading.performs() {
        draws
    } else {
        &settled
    };
    let act = proposed(
        &standing.object.asked.proposal,
        draws,
        memory,
        standing
            .object
            .reading
            .running()
            .then(|| standing.object.id.as_str()),
    );
    let reading = &standing.object.reading;
    let (state, outcome) = state(reading);
    let card = Card {
        by: standing.object.asked.proposer.on_wire(
            &standing.object.asked.proposal,
            &standing.object.asked.asked,
        ),
        ..card::at(card::of(&act), reading)
    };
    wire::ProposalRow {
        index,
        proposal: standing.object.id.clone(),
        over: standing
            .object
            .said
            .iter()
            .map(ToString::to_string)
            .collect(),
        card,
        act,
        why: standing.object.asked.reasons.why().to_owned(),
        sources: standing.object.asked.reasons.sources().to_vec(),
        at: stamp(standing.asking.at),
        state,
        outcome,
        tries: u32::try_from(standing.object.tries()).unwrap_or(u32::MAX),
        turn: standing.asking.after_turn,
        coding: None,
        announced: None,
        revises: standing.revises.map(|revised| wire::Revises {
            card: revised.card,
            carried: revised.carried,
        }),
    }
}

/// The title of the card that shows `proposal`.
#[must_use]
pub fn title(proposal: &Proposal) -> String {
    card::of(&proposed(proposal, &Undrawn, None, None)).title
}

/// A proposal as its card shows it; `running` names the card while its flow runs.
fn proposed(
    proposal: &Proposal,
    draws: &dyn Draw,
    memory: Option<&wire::MemoryPayload>,
    running: Option<&str>,
) -> ProposedAct {
    match proposal {
        Proposal::Email(draft) => ProposedAct::Email {
            account: draft.account.clone(),
            to: draft.to.clone(),
            cc: draft.cc.clone(),
            subject: draft.subject.clone(),
            body: draft.body.clone(),
            attachments: draft.attachments.iter().map(card_file).collect(),
            held: held_in(&draft.body, draws),
        },
        Proposal::Forward(forward) => forward_on_wire(forward),
        Proposal::Changes(changeset) => {
            let chain = changeset.chain().to_owned();
            changes_on_wire(draws.shown(changeset), |changes, problem| {
                ProposedAct::Changes {
                    chain,
                    changes,
                    problem,
                }
            })
        }
        Proposal::Act(act) => act_on_wire(act, running, draws),
        Proposal::Remember(Remembering {
            text,
            kind,
            replaces,
        }) => remember_on_wire(&words(text, memory), *kind, replaces, memory),
        Proposal::Decide(draft) => suzatary_inbox::secretary::decide::on_wire(draft),
    }
}

fn session_on_wire(session: &suzatary_inbox::coding::Session) -> CodingSession {
    use suzatary_inbox::coding::Session;
    use suzatary_memory::coding_report::Lines;
    match session {
        Session::Fired { id, url, link, at } => CodingSession::Fired {
            id: id.to_string(),
            url: url.to_string(),
            link: link.to_string(),
            at: at.clone(),
        },
        Session::Reported { id, branch, report } => CodingSession::Reported {
            id: id.to_string(),
            branch: branch.to_string(),
            report: report.as_ref().map(|report| &report.text).to_string(),
            stat: report
                .get()
                .map(|report| report.stat.as_slice())
                .unwrap_or_default()
                .iter()
                .map(|file| {
                    let (added, removed) = match file.lines {
                        Lines::Text { added, removed } => (Some(added), Some(removed)),
                        Lines::Binary => (None, None),
                    };
                    CodingFile {
                        path: file.path.as_str().to_owned(),
                        added,
                        removed,
                    }
                })
                .collect(),
        },
        Session::Merged { id, sha } => CodingSession::Merged {
            id: id.to_string(),
            sha: sha.as_str().to_owned(),
        },
        Session::Dropped { id, reason } => CodingSession::Dropped {
            id: id.to_string(),
            reason: reason.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prodrome_data::literal::codec::Literal;
    use suzatary_mail::mail::address::EmailAddress;
    use suzatary_mail::mail::slot::Slot;

    /// The card that asks for a slot names that slot, as the wire kind, and its act reads back from
    /// the store as the same slot: a tap on it asks for that grant and no other.
    #[test]
    fn the_card_of_each_consent_asks_for_its_own_slot() {
        let account = EmailAddress::new("ada@example.test").expect("an address");
        for slot in Slot::ALL {
            let act = Act::Consent(SlotConsent {
                slot,
                account: account.clone(),
            });
            let shown = act_on_wire(&act, None, &Undrawn);
            assert_eq!(
                shown,
                ProposedAct::consent(
                    slot,
                    account.as_str().to_owned(),
                    act.sentence(Undrawn.release())
                )
            );
            assert_eq!(
                serde_json::to_value(&shown).expect("serialises")["kind"],
                slot.kind()
            );
            let stored = Act::from_value(act.to_value()).expect("reads back");
            assert_eq!(stored, act);
        }
    }

    /// A tap the box refused for what the card holds meets the same refusal again, so no card of
    /// any stored kind offers Try again after one; a failure of the box's own may pass, so a card
    /// with a yes offers it.
    #[test]
    fn no_card_offers_try_again_after_a_permanent_refusal() {
        use prodrome_data::event::EventVocabulary;
        use suzatary_base::refusal::Status;
        use suzatary_inbox::secretary::inbox_event::{InboxEvent, InboxVocabulary};
        use suzatary_inbox::secretary::inbox_reading::Answer;
        use suzatary_inbox::wire::inbox::Asks;
        let words = EventVocabulary::<InboxEvent>::new(&InboxVocabulary);
        let statuses = [
            Status::BadRequest,
            Status::Forbidden,
            Status::NotFound,
            Status::Conflict,
            Status::UnprocessableEntity,
            Status::TooLarge,
            Status::TooManyRequests,
            Status::UpgradeRequired,
            Status::OtherBuild,
            Status::Wipe,
            Status::Internal,
        ];
        for line in include_str!("../../../inbox/tests/acts.golden").lines() {
            let stored = prodrome_data::literal::parse_literal(line, &words).expect("a stored act");
            let proposal = Proposal::from_value(stored).expect("a proposal");
            let card = card::of(&proposed(&proposal, &Undrawn, None, None));
            let yes = card
                .answers
                .iter()
                .any(|answer| !matches!(answer.asks, Asks::Always { .. }));
            for status in statuses {
                let tried = Tried::of(&Refusal::new(status, "no"));
                let passes = matches!(tried, Tried::NotSent { .. });
                let after = card::at(
                    card.clone(),
                    &Reading::One(Answer {
                        name: prodrome_data::event::Hash::new("a".repeat(64)).expect("hex"),
                        at: Datetime::new(2026, 9, 28, 9, 0, 0, 0).expect("an instant"),
                        response: Responded::Tried { attempt: 1, tried },
                    }),
                );
                let again = after
                    .answers
                    .iter()
                    .any(|answer| answer.label == "Try again");
                assert_eq!(again, passes && yes, "{line} after {status:?}");
            }
        }
    }
}
