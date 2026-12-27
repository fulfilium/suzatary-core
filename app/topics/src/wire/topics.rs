use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use suzatary_held::attachment::Attachment;
use ts_rs::TS;

use suzatary_base::opaque::Opaque;
use suzatary_base::reference::Reference;
use suzatary_conversations::secretary::store;
use suzatary_inbox::wire::inbox::{Asker, Card, CodingSession, ProposedAct};
use suzatary_memory::secretary::memory;
use suzatary_memory::secretary::words;
use suzatary_signatures::wire::signatures::FailedChain;
use suzatary_todo::wire::todo::Fulfillment;

/// The route's match over `Turn` has no wildcard.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "who", rename_all = "lowercase")]
pub enum Speaker {
    Person {
        #[ts(type = "Array<string>")]
        references: Vec<Reference>,
        attachments: Vec<AttachmentRow>,
        queued: bool,
    },
    Model {
        /// Split at top-level blank lines.
        blocks: Vec<BlockRow>,
    },
    Verb {
        verb: String,
        outcome: VerbOutcome,
    },
    Act {
        #[ts(type = "Array<string>")]
        references: Vec<Reference>,
        /// The actor the gate admitted; the page says "You" when it is the reader.
        by: String,
    },
    /// A note of the box's own state, or another's words it relays; never the owner's.
    Box {
        #[ts(type = "Array<string>")]
        references: Vec<Reference>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, FromJson, TS)]
#[serde(rename_all = "lowercase")]
pub enum Attempt {
    Current,
    Earlier,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, FromJson, TS)]
pub struct AttachmentRow {
    pub id: String,
    /// `application/pdf` or an image type.
    pub media_type: String,
    /// `""` for a photo, which the phone redraws.
    pub name: String,
    /// Where in the owner's Drive; `""` for a file on the box.
    pub private: String,
}

/// `text` is the least trusted string served and is drawn as text.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, FromJson, TS)]
pub struct TurnRow {
    /// Absolute; an `?about=` window has gaps.
    pub index: usize,
    pub text: String,
    pub at: String,
    /// `index` still names an earlier attempt's turn.
    pub attempt: Attempt,
    /// When set, `text` is the box's sentence for it, never anybody's words.
    pub gone: Option<TurnGone>,
    #[serde(flatten)]
    #[ts(flatten)]
    pub who: Speaker,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "why", rename_all = "lowercase")]
pub enum TurnGone {
    Asked {
        by: String,
    },
    Forgot {
        fact: memory::FactId,
    },
    /// Their key is not here: lost in a restore, or never given to this replica.
    Missing,
    /// Locked under older redaction rules, they do not pass the current ones.
    Withheld,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub struct BlockRow {
    /// Its typst with the blank line that ends it.
    pub source: String,
    pub plain: String,
    pub kind: suzatary_base::answer::Kind,
    pub drawing: BlockDrawing,
}

/// How a block is drawn: typst's HTML through the tripwire, or its source as text.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "is", rename_all = "lowercase")]
pub enum BlockDrawing {
    /// Not drawn yet: it names `html`, fails, or trips the wire. Its source is shown.
    Source,
    Html {
        html: String,
    },
    /// The box will not draw it, now or on any later ask: its source is shown, and says so.
    Refused,
}

/// By hand: `Kind`'s source is one of the sources an answer's render is named by, so it derives no
/// more than it must.
impl std::hash::Hash for BlockRow {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.source.hash(h);
        self.plain.hash(h);
        std::mem::discriminant(&self.kind).hash(h);
        self.drawing.hash(h);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "is", rename_all = "lowercase")]
pub enum VerbOutcome {
    Answered,
    Refused,
    Remembered { receipt: Receipt },
}

/// Its words are read from the memory by number, so a forgotten fact's receipt has none.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Receipt {
    Standing {
        fact: memory::FactId,
        /// Model text, drawn as text.
        text: String,
    },
    Forgotten {
        fact: memory::FactId,
    },
    /// By a consolidation: its words are gone, and `into` says what they said.
    Merged {
        fact: memory::FactId,
        into: memory::FactId,
    },
    /// The memory would not read, or holds no words for it that are not forgotten.
    Unread {
        fact: memory::FactId,
    },
}

/// `GET /api/secretary/memory`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub struct MemoryPayload {
    /// Oldest first.
    pub facts: Vec<FactRow>,
    pub cap: u32,
    /// Oldest first: a receipt naming one says so.
    pub forgotten: Vec<memory::FactId>,
    /// By the consolidation: a receipt naming one says so.
    pub merged: Vec<MergedFact>,
    /// By the name a card gives them: a card whose name is not here has had its words deleted.
    pub cards: Vec<CardWords>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub struct CardWords {
    /// 64 hex.
    pub text: String,
    /// Model text, drawn as text.
    pub fact: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub struct MergedFact {
    pub fact: memory::FactId,
    pub into: memory::FactId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub struct FactRow {
    pub id: memory::FactId,
    pub at: String,
    /// Model text, drawn as text.
    pub fact: String,
    pub kind: memory::Kind,
    pub said: FactSaid,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "how", rename_all = "lowercase")]
pub enum FactSaid {
    Said {
        on: SaidOn,
    },
    Merged {
        from: Vec<memory::FactId>,
        /// At least one.
        origins: Vec<SaidOn>,
        round: SaidOn,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SaidOn {
    Turn { conversation: String, turn: u32 },
    Tapped { conversation: String, proposal: u32 },
}

/// `outcome` beside it stays free text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[serde(rename_all = "lowercase")]
pub enum ProposalState {
    Standing,
    Sent,
    /// A tap failed and nothing happened: Try again or Dismiss.
    Failed,
    /// A tap was refused for a cause a tap again meets, and nothing happened: Dismiss.
    Refused,
    /// A tap did part of the act and stopped: Try again finishes it, or Dismiss.
    Unfinished,
    /// A tap failed and it may have happened: never performed again until checked.
    Unknown,
    /// A send that may have gone, which the owner has checked.
    Checked,
    Dismissed,
    /// A later draft replaced it unseen, so it is not the owner's no.
    Superseded,
    /// The box or the secretary took it back; `outcome` says why. Not the owner's no.
    Withdrawn,
    /// Taken back because it was done another way; `outcome` says what the box saw.
    DoneElsewhere,
    /// A changeset's acts are on the chain; nothing left the box.
    Applied,
    /// An act's device-code flow is running; a second tap is refused.
    Started,
    Acted,
    /// A look ended, with a page or without; `outcome` is the whole sentence.
    Looked,
    /// Its responses read as no state (a check of nothing): shown with why, never acted on.
    Unreadable,
}

/// Where the owner's decision on a card stands on one device, as that device's journal reads it
/// (`suzatary_store::replica::journal`). The box draws every row `Undecided`, or `Taken` once it
/// holds a tap that no response answers; the device sets the rest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Decided {
    Undecided {},
    Decided { standing: CardStanding },
}

/// What a card says of a decision the device holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CardStanding {
    /// The device holds it back until `until` (milliseconds on its clock), so Undo can drop it.
    Held {
        #[ts(type = "number")]
        until: i64,
    },
    /// The journal holds it and no object spells it yet.
    Kept {},
    /// The core would not spell it as an object, so the device keeps it until the person lets it go.
    Unmade {},
    /// An object spells it and the box has not taken it.
    Sending {},
    /// The box keeps it until this device is trusted.
    AwaitingTrust {},
    /// The box refused it for good, in its own words.
    Refused { why: String },
    /// The box holds it and no response answers it.
    Taken {},
}

/// Every field whole: the tap names an index, so what is shown is exactly what is sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub struct ProposalRow {
    /// What the box's routes name: the card's place in its conversation.
    pub index: usize,
    /// What a tap names: the filed proposal, so its signature covers what was shown.
    pub proposal: String,
    /// The names of the proposal's heads in the state it was drawn from, never empty: a tap rests
    /// on them, so it says what its person saw.
    pub over: Vec<String>,
    pub act: ProposedAct,
    pub card: Card,
    pub why: String,
    /// Never empty.
    #[ts(type = "Array<string>")]
    pub sources: Vec<Reference>,
    pub at: String,
    pub state: ProposalState,
    pub decided: Decided,
    /// The transport's words, the recipients, or the owner's reason; `""` while standing.
    pub outcome: String,
    pub tries: u32,
    /// Turns standing before it; drawn after turn `turn - 1`, never renumbered.
    pub turn: usize,
    pub coding: Option<CodingSession>,
    /// While its act runs, what the box said it waits for; `None` otherwise.
    pub announced: Option<String>,
    /// In the same conversation; `None` for a first asking.
    pub revises: Option<Revises>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub struct Revises {
    pub card: usize,
    /// Changeset rows the replaced card already asked for; `0` unless both are changesets.
    pub carried: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, FromJson, TS)]
pub struct InboxProposal {
    pub id: String,
    #[ts(type = "string")]
    pub asked: suzatary_base::reference::ProposalRef,
    #[ts(type = "string | null")]
    pub serves: Option<suzatary_base::reference::TodoRef>,
    pub headline: String,
    pub by: Asker,
    pub why: String,
    pub state: InboxState,
    pub value: Option<Fulfillment>,
    pub at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum InboxState {
    Open {},
    Completed {
        at: String,
    },
    Cancelled {
        at: String,
    },
    /// Never waiting, since nothing acts on it.
    Unreadable {
        reason: String,
    },
}

/// `GET /api/inbox`.
#[derive(Debug, Clone, PartialEq, Serialize, FromJson, TS)]
pub struct InboxProposalsPayload {
    pub at: String,
    /// Oldest first.
    pub proposals: Vec<InboxProposal>,
    pub failed: Vec<FailedChain>,
}

/// `GET /api/secretary/conversations/<id>`, windowed and filtered; every index is absolute.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub struct ConversationPayload {
    pub id: String,
    pub title: String,
    /// The model its opening named; empty where it names none.
    pub model: String,
    pub opened: String,
    pub turns: Vec<TurnRow>,
    /// The name of each row of `turns`' line, in the same order: what an erasure names.
    pub lines: Vec<String>,
    /// Each line this device wrote that the box does not hold, beside the box's last ruling on it;
    /// a tab's own reading alone fills it, and the box's is empty.
    pub waiting: Vec<Waiting>,
    /// Every proposal whose round was kept, never windowed.
    pub proposals: Vec<ProposalRow>,
    /// Never windowed.
    pub unplaced: Vec<UnplacedProposal>,
    /// The page polls while this is not `idle`.
    pub state: store::ConversationState,
    /// The earliest index carried, `total` when empty.
    pub first: usize,
    pub total: usize,
    /// As `Stored::rewind` would take it.
    pub again: Option<usize>,
}

/// An own line the box does not hold, and the box's last ruling on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub struct Waiting {
    /// The own line's name, or for an `Again` the question it asks again; an `Again` gives no words
    /// back, so a refusal for good names its own line, which is what acting on it names.
    pub line: String,
    pub ruling: Ruling,
}

/// The line stays a fact on the device whatever the ruling.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "type")]
pub enum Ruling {
    /// Not answered yet: it goes with the next hand-over.
    Unsent,
    /// Refused until its signer is trusted.
    Trust,
    /// Not taken yet, in the rule's words: posted again.
    Later { why: String },
    /// Refused for good, in the box's words: the conversation reads without it, and its words stay
    /// on the device until the person acts on them.
    Refused { why: String, words: Given },
    /// Refused for good, in the box's words, and the line gave no words back: only what it did.
    /// `own` is the line itself, which acting on the refusal names; `Waiting::line` is the turn the
    /// refusal is drawn on.
    Declined {
        why: String,
        act: Doing,
        own: String,
    },
}

impl Ruling {
    /// Whether the box refused the line for good, whatever it gives back.
    #[must_use]
    pub fn is_final(&self) -> bool {
        match self {
            Ruling::Refused { .. } | Ruling::Declined { .. } => true,
            Ruling::Unsent | Ruling::Trust | Ruling::Later { .. } => false,
        }
    }
}

/// What a refused line did that gives no words back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, FromJson, TS)]
#[serde(rename_all = "lowercase")]
pub enum Doing {
    Stop,
    Regenerate,
    Erase,
}

/// What a line refused for good gives the person back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "type")]
pub enum Given {
    /// A question whole, as the composer holds one, each file as the upload answered it, to seal
    /// again.
    Question {
        text: String,
        references: Vec<String>,
        files: Vec<AttachmentRow>,
        #[ts(type = "unknown[]")]
        attachments: Vec<Opaque>,
    },
    /// A title, taken back where a title is edited.
    Title { title: String },
    /// An edit's question whole, as [`Given::Question`], and the line of the question it edits:
    /// taken back as an edit of that question, so Send seals a fresh edit.
    Edit {
        question: String,
        text: String,
        references: Vec<String>,
        files: Vec<AttachmentRow>,
        #[ts(type = "unknown[]")]
        attachments: Vec<Opaque>,
    },
}

impl Ruling {
    #[must_use]
    pub fn of(ruling: suzatary_lines::secretary::held_replica::Ruling, own: String) -> Self {
        use suzatary_lines::secretary::held_replica::Ruling as Core;
        use suzatary_lines::secretary::own_line::{Act as Done, Words};
        match ruling {
            Core::Declined { why, act } => Ruling::Declined {
                why,
                act: match act {
                    Done::Stop => Doing::Stop,
                    Done::Regenerate => Doing::Regenerate,
                    Done::Erase => Doing::Erase,
                },
                own,
            },
            Core::Unsent => Ruling::Unsent,
            Core::Trust => Ruling::Trust,
            Core::Later { why } => Ruling::Later { why },
            Core::Refused { why, words } => Ruling::Refused {
                why,
                words: match words {
                    Words::Question {
                        text,
                        references,
                        attachments,
                    } => Given::Question {
                        text,
                        references: references.iter().map(ToString::to_string).collect(),
                        files: attachments.iter().map(AttachmentRow::from).collect(),
                        attachments: attachments
                            .iter()
                            .filter_map(|a| serde_json::to_value(a).ok().map(Opaque))
                            .collect(),
                    },
                    Words::Title(title) => Given::Title { title },
                    Words::Edit {
                        question,
                        text,
                        references,
                        attachments,
                    } => Given::Edit {
                        question: question.to_hex(),
                        text,
                        references: references.iter().map(ToString::to_string).collect(),
                        files: attachments.iter().map(AttachmentRow::from).collect(),
                        attachments: attachments
                            .iter()
                            .filter_map(|a| serde_json::to_value(a).ok().map(Opaque))
                            .collect(),
                    },
                },
            },
        }
    }
}

/// Drawn with why, and nothing acts on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
pub struct UnplacedProposal {
    pub index: usize,
    pub why: store::Unheld,
}

/// One row of the conversations' list: what the skeleton says of a conversation, read before any
/// of its words, and its words as the device holds them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct ConversationRow {
    pub id: String,
    /// As its opening's unsealed shape says, which the skeleton carries: never read from words.
    pub kind: store::Kind,
    pub opened: String,
    pub turns: u32,
    pub last_at: String,
    pub words: RowWords,
}

/// A row's words: its title, its last line with words and its proposals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(tag = "held", rename_all = "lowercase")]
pub enum RowWords {
    Read {
        title: String,
        last: String,
        standing: usize,
        unplaced: Vec<UnplacedProposal>,
    },
    /// The device lacks this many of the lines they are read from, and asks for them.
    NotHere { lines: usize },
    /// A line they are read from does not read on this device.
    Unread {},
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct SearchPayload {
    pub query: String,
    /// Newest first.
    pub hits: Vec<suzatary_conversations::secretary::search::Hit>,
    /// How many conversations it read, of the `of` this device knows of: every one only where
    /// the two are equal and `of` counts every conversation.
    pub searched: usize,
    pub of: usize,
    pub counted: Counted,
}

/// What a search's `of` counts: every conversation the box holds, or those the device has heard
/// of while its pull of the skeleton goes on, so more may come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "SearchCounted")]
pub enum Counted {
    Every,
    SoFar,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct StreamPayload {
    /// The newest a page asked for, oldest first.
    pub rounds: Vec<StreamRound>,
    pub total: usize,
    /// Each line of the default conversation this device wrote that the box does not hold and has
    /// not refused for good, beside the round it opens; a tab's own reading alone fills it.
    pub waiting: Vec<RoundWaiting>,
    /// Each line of the default conversation the box refused for good, as a conversation's
    /// `waiting` holds them; a tab's own reading alone fills it.
    pub refused: Vec<Waiting>,
}

/// The box's last ruling on the line that opens a round of the stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct RoundWaiting {
    /// The round's target.
    pub target: String,
    pub ruling: Ruling,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, FromJson, TS)]
pub struct StreamRound {
    /// `round:<conversation>/<turn>`, the target its topics are on.
    pub target: String,
    pub conversation: String,
    pub title: String,
    pub turn: usize,
    pub opening: TurnRow,
    pub asked: RoundAsked,
    /// Its last model turn with words; absent while it is going or when it said nothing.
    pub answer: Option<TurnRow>,
    /// Each in its current spelling, sorted.
    pub topics: Vec<RoundTopic>,
    pub room: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, FromJson, TS)]
pub struct RoundTopic {
    pub topic: String,
    pub by: crate::secretary::topics::provenance::Provenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, FromJson, TS)]
#[serde(tag = "by", rename_all = "lowercase")]
pub enum RoundAsked {
    Person {},
    /// One of the box's own rounds: `title` in its place, the question behind a disclosure.
    Box {
        title: String,
    },
}

/// The most rounds first (`topics::reading::in_use`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct TopicsPayload {
    pub topics: Vec<TopicInUse>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct TopicInUse {
    pub topic: String,
    pub rounds: usize,
    /// Names concurrent renames disagree on, sorted; empty when none do.
    pub disputed: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct ConversationsPayload {
    /// Newest first.
    pub conversations: Vec<ConversationRow>,
}

impl From<&Attachment> for AttachmentRow {
    fn from(attachment: &Attachment) -> Self {
        Self {
            id: attachment.id.to_string(),
            media_type: attachment.media_type.as_str().to_owned(),
            name: attachment.name.clone().unwrap_or_default(),
            private: attachment
                .private
                .as_ref()
                .map(|copy| copy.path.to_string())
                .unwrap_or_default(),
        }
    }
}

impl From<&words::Gone> for TurnGone {
    fn from(gone: &words::Gone) -> Self {
        use suzatary_memory::secretary::erasure::Erasure;
        use suzatary_memory::secretary::words::Gone;
        match gone {
            Gone::Erased {
                erasure: Erasure::Asked { by },
            } => Self::Asked {
                by: by.as_str().to_owned(),
            },
            Gone::Erased {
                erasure: Erasure::Forgot { fact },
            } => Self::Forgot { fact: *fact },
            Gone::Missing => Self::Missing,
            Gone::Withheld => Self::Withheld,
        }
    }
}

impl ProposalState {
    /// The card still asks the owner for an answer.
    #[must_use]
    pub const fn asks(self) -> bool {
        matches!(
            self,
            ProposalState::Standing
                | ProposalState::Failed
                | ProposalState::Refused
                | ProposalState::Unfinished
        )
    }
}

impl ProposalRow {
    /// Whether the box draws this card against its chain, so its whole row is the box's: a
    /// changeset, a secret and a connection count what they draw, a bundle's words are the
    /// release's, and a coding session's report is read on the box.
    #[must_use]
    pub fn drawn_by_the_box(&self) -> bool {
        use suzatary_inbox::wire::inbox::CodingSession as Coding;
        let by_act = match &self.act {
            ProposedAct::Changes { .. }
            | ProposedAct::Secret { .. }
            | ProposedAct::Connect { .. }
            | ProposedAct::Disconnect { .. }
            | ProposedAct::Grant { .. } => true,
            ProposedAct::Email { .. }
            | ProposedAct::Forward { .. }
            | ProposedAct::Web { .. }
            | ProposedAct::Patch { .. }
            | ProposedAct::Drive { .. }
            | ProposedAct::CodingSession { .. }
            | ProposedAct::Device { .. }
            | ProposedAct::SignIn { .. }
            | ProposedAct::UnlockStore { .. }
            | ProposedAct::Erase { .. }
            | ProposedAct::Retract { .. }
            | ProposedAct::Afresh { .. }
            | ProposedAct::Noise { .. }
            | ProposedAct::Restore { .. }
            | ProposedAct::SignInCode { .. }
            | ProposedAct::AuthCode { .. }
            | ProposedAct::CalendarEvent { .. }
            | ProposedAct::Remember { .. }
            | ProposedAct::Consolidate { .. }
            | ProposedAct::Decision { .. }
            | ProposedAct::Auth { .. }
            | ProposedAct::AuthSend { .. }
            | ProposedAct::AuthCalendar { .. } => false,
        };
        by_act || matches!(self.coding, Some(Coding::Reported { .. }))
    }

    /// Whether the card reads the memory's words: it remembers or consolidates.
    #[must_use]
    pub const fn reads_memory(&self) -> bool {
        matches!(
            self.act,
            ProposedAct::Remember { .. } | ProposedAct::Consolidate { .. }
        )
    }
}

impl TurnRow {
    /// Whether the turn reads the memory's words: a verb that remembered.
    #[must_use]
    pub const fn reads_memory(&self) -> bool {
        matches!(
            self.who,
            Speaker::Verb {
                outcome: VerbOutcome::Remembered { .. },
                ..
            }
        )
    }
}

/// What a person changes of the topics, in the words a page sends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum TopicWrite {
    Add { target: String, topic: String },
    Remove { target: String, topic: String },
    Rename { from: String, to: String },
}
