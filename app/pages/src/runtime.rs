//! What this application adds to `prosopon`'s vocabulary: a page's context, its host's effects (`AppEffect`),
//! its readings (`Local`) and keys.

use prodrome_json::FromJson;
use prosopon::{Never, Slot};
use serde::Serialize;
pub(crate) use suzatary_api::wire::{Lifecycle, Revision, TodoWrite};
use suzatary_inbox::secretary::inbox::ProposalId;
pub use suzatary_topics::wire::topics::TopicWrite;
use ts_rs::TS;
use viewtree::asks::Handle;
use viewtree::{Beside, Subs, Text};

use crate::held::Pricing;
use crate::restore::Lands;
use crate::zone::Offset;

#[derive(Debug, Clone, Copy, PartialEq, Eq, FromJson, TS)]
#[serde(rename_all = "snake_case")]
pub enum Gate {
    Writes,
    /// It has an actor, but this device does not write as it yet.
    Reads,
    /// It names no actor.
    Views,
}

#[derive(Debug, Clone, FromJson, TS)]
pub struct Context {
    pub gate: Gate,
    pub reach: Reach,
    /// Oldest first, each from the instant it starts.
    pub offsets: Vec<Offset>,
    pub keys: Keys,
    /// Whether a page this tile opens would be drawn beside it (`tiles::Opens`).
    pub opens: Opens,
    /// Seconds this device's clock reads ahead of the box's, as the last answer said.
    #[ts(type = "number | null")]
    pub clock: Option<i64>,
    /// The actor this device writes as.
    pub actor: Option<String>,
}

/// Whether the device has a keyboard beside a fine pointer, or is touched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromJson, TS)]
pub enum Keys {
    Physical,
    Touch,
}

/// Whether a page the tile opens would be drawn beside it, on this viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, FromJson, TS)]
pub enum Opens {
    Beside,
    Over,
}

/// What a login that may not write is told where a box to write in would be.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
#[serde(tag = "type")]
pub enum Reach {
    Writes,
    /// The box has not said who it is yet.
    Waits,
    Reads {
        said: String,
        settings: bool,
        key: Untrusted,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, FromJson, TS)]
#[serde(rename_all = "snake_case")]
pub enum Untrusted {
    Untrusted,
    Revoked,
    NotTheKey,
}

pub type Effect<A> = prosopon::Effect<A, Body, AppEffect<A>>;

pub(crate) fn act<A>(ask: A, act: Act) -> Effect<A> {
    Effect::Other(AppEffect::Act { ask, act })
}

/// A refusal drawn under its field, said to a screen reader at once: the field's own words are not a live region.
pub(crate) fn alert<A>(words: String) -> Effect<A> {
    Effect::Announce {
        words,
        politeness: prosopon::Politeness::Assertive,
    }
}

pub type Input<H, A, S = Never, B = Text> = prosopon::Input<Context, H, A, S, B>;

/// The `Program::holds` of a page whose messages carry the host's inputs as `Msg::Host`: a reading
/// of the context or of a held ask waits as the newest of its source, and every other message is a
/// change.
macro_rules! holds_input {
    () => {
        fn holds(msg: &Msg) -> Option<viewtree::Source<Self::Slot>> {
            let Msg::Host(input) = msg else { return None };
            input.reading_of()
        }
    };
}
pub(crate) use holds_input;

/// A page's flags: this application's context, and where the page was opened.
pub type Opened<A> = prosopon::Opened<Context, A>;

/// An input as the host prints it, each ask a handle.
pub type Wire = Input<Handle, Handle, Handle, Beside>;

pub type Sub = prosopon::Sub<Local, KeyKind>;

/// The sources of a page at one model.
pub(crate) type Listening<H, A, S = Never> = Subs<Slot<H, A, S>, Sub>;

/// A source and the slot it is named by.
pub(crate) type Listens<H, A, S = Never> = (Slot<H, A, S>, Sub);

/// The effects only this application's host performs, beside `prosopon`'s.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type")]
pub enum AppEffect<A> {
    /// The window read again, as a reader that has just come reads it.
    AgainWindow { id: String, window: Window },
    /// Put a new key in this device's place, answered with `null`.
    NewKey { ask: A },
    /// The instant, in milliseconds of the epoch, answered in the step that asks: what the person did is written before
    /// the page can go.
    Now { ask: A },
    SetRegister {
        register: Register,
        #[ts(type = "unknown")]
        value: serde_json::Value,
    },
    /// Pull every store now.
    Sync,
    /// The phone's own notification settings for this app, asked of the app that holds the page.
    PhoneSettings,
    /// A write kept in the tab's replica of its store, answered once with `Kept`.
    Act { ask: A, act: Act },
    /// What an answer needs beside its words and only the tab can make, answered with
    /// the sealed value or the vouch.
    Seal { ask: A, at: AskedCard, seal: Proof },
    /// Forget the value kept under `kept`: nothing sends it again.
    ForgetSecret { kept: String },
    /// A picked file's bytes kept on the device under their hash, until the box has them.
    Hold {
        #[ts(type = "string")]
        id: suzatary_held::attachment::AttachmentId,
        /// The bytes, as the pick gave them.
        base64: String,
    },
    /// The device lets go of a file it held.
    LetGo {
        #[ts(type = "string")]
        id: suzatary_held::attachment::AttachmentId,
    },
    /// The bytes the device holds under `id` put at `/api/uploads/<id>?private=<name>`, answered once
    /// with the box's `Uploaded`.
    Put {
        ask: A,
        #[ts(type = "string")]
        id: suzatary_held::attachment::AttachmentId,
        name: String,
    },
    /// A question for the core in the tab's worker, answered once as [`Input::Answered`].
    Core { ask: A, question: Core },
    /// Write the open chain's replica over from the box, dropping exactly the unsent objects named.
    Reset { losses: Vec<String> },
    /// Say `words` with an Undo for `lasts_ms`, answered once as [`Input::Answered`] with an [`Offered`].
    Undoable {
        ask: A,
        words: String,
        lasts_ms: u64,
    },
    /// Let go of the sheet this page is.
    Shut,
    /// Let go of the sheet this page is, then give the page below it this key.
    Press { key: Keyed },
    /// Put the box where its page was kept.
    Restore { lands: Lands },
    /// An act of the strip that the shell does.
    Strip { press: crate::strip::Press },
}

impl<A, B> prosopon::Asks<A, B> for AppEffect<A> {
    type Mapped = AppEffect<B>;

    fn map(self, f: &mut impl FnMut(A) -> B) -> AppEffect<B> {
        match self {
            AppEffect::AgainWindow { id, window } => AppEffect::AgainWindow { id, window },
            AppEffect::NewKey { ask } => AppEffect::NewKey { ask: f(ask) },
            AppEffect::Now { ask } => AppEffect::Now { ask: f(ask) },
            AppEffect::SetRegister { register, value } => {
                AppEffect::SetRegister { register, value }
            }
            AppEffect::Sync => AppEffect::Sync,
            AppEffect::PhoneSettings => AppEffect::PhoneSettings,
            AppEffect::Act { ask, act } => AppEffect::Act { ask: f(ask), act },
            AppEffect::Seal { ask, at, seal } => AppEffect::Seal {
                ask: f(ask),
                at,
                seal,
            },
            AppEffect::ForgetSecret { kept } => AppEffect::ForgetSecret { kept },
            AppEffect::Hold { id, base64 } => AppEffect::Hold { id, base64 },
            AppEffect::LetGo { id } => AppEffect::LetGo { id },
            AppEffect::Put { ask, id, name } => AppEffect::Put {
                ask: f(ask),
                id,
                name,
            },
            AppEffect::Core { ask, question } => AppEffect::Core {
                ask: f(ask),
                question,
            },
            AppEffect::Reset { losses } => AppEffect::Reset { losses },
            AppEffect::Undoable {
                ask,
                words,
                lasts_ms,
            } => AppEffect::Undoable {
                ask: f(ask),
                words,
                lasts_ms,
            },
            AppEffect::Shut => AppEffect::Shut,
            AppEffect::Press { key } => AppEffect::Press { key },
            AppEffect::Restore { lands } => AppEffect::Restore { lands },
            AppEffect::Strip { press } => AppEffect::Strip { press },
        }
    }
}

/// How the notice of an [`AppEffect::Undoable`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromJson, TS)]
#[serde(tag = "type")]
pub enum Offered {
    Pressed,
    /// The window passed with no press.
    Lapsed,
}

/// Whether the notice ended in a press. The handler of [`AppEffect::Undoable`] refuses nothing.
pub(crate) fn pressed(answer: &viewtree::Answer) -> bool {
    matches!(prosopon::answered(answer.clone()), Ok(Offered::Pressed))
}

/// A question the core in the tab's worker answers (`web/src/stores/questions.ts`).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum Core {
    /// The chain's fold, as the page asks it on opening.
    Fold,
    /// What the list of `chain` is now drawn at: the device keeps it with the rows.
    Priced { chain: String, pricing: Pricing },
    /// A line sealed as this tab's and handed to the box (`Line`): answered `{name, conversation}`
    /// once the box holds a line that begins a conversation alone, and at once for every other.
    Line { line: Sealing },
    /// The person acted on the refusals of these own lines, by name (`Acted`): the device lets
    /// their words go.
    Acted { lines: Vec<String> },
    /// A todo's thirty days at an instant (`Thirty`).
    Thirty {
        chain: String,
        id: String,
        #[ts(type = "number")]
        ms: i64,
    },
}

/// A line a page asks the tab to seal, as `Lines.seal` of the core reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum Sealing {
    /// A conversation set up from the template named `template`, offered under `title`.
    SetUp { template: String, title: String },
    /// A person's question in `conversation`.
    Say {
        conversation: String,
        #[serde(flatten)]
        question: Asking,
    },
    /// The answer of `conversation` stopped.
    Stop { conversation: String },
    /// `conversation` named `title`.
    Rename { conversation: String, title: String },
    /// The words of the lines of `conversation` named, erased.
    Erase {
        conversation: String,
        lines: Vec<String>,
    },
    /// The question of `conversation` whose line is named `question` asked again, over the lines
    /// named `seen`, those the page drew.
    Again {
        conversation: String,
        question: String,
        how: AskedAgain,
        seen: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum AskedAgain {
    /// As it was.
    Regenerate,
    /// In the words the person edited it to, with its new files, and the question's own files it
    /// keeps, by id.
    Edit { say: Asking, keeps: Vec<String> },
}

/// A question as a tab seals it: its words, what it points at, and each file as the upload
/// answered it with the name the person gave it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub(crate) struct Asking {
    pub(crate) text: String,
    pub(crate) references: Vec<String>,
    pub(crate) files: Vec<Filed>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub(crate) struct Filed {
    #[ts(type = "unknown")]
    pub(crate) attachment: serde_json::Value,
    pub(crate) name: String,
}

impl Filed {
    /// The upload's id, as its answer names it.
    pub(crate) fn id(&self) -> &str {
        self.attachment
            .get("id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
    }
}

impl Asking {
    /// What `sent` asks: each file the upload answered, named as its row is.
    pub(crate) fn of(sent: &crate::composer::Sent) -> Self {
        let files = sent
            .attachments
            .iter()
            .filter_map(|attachment| {
                let id = attachment.get("id")?.as_str()?;
                let row = sent.files.iter().find(|row| row.id == id)?;
                Some(Filed {
                    attachment: attachment.clone(),
                    name: row.name.clone(),
                })
            })
            .collect();
        Self {
            text: sent.text.clone(),
            references: sent.references.clone(),
            files,
        }
    }
}

/// A line sealed: its conversation, a new one's the id of its opening line.
#[derive(Debug, FromJson)]
pub(crate) struct Sealed {
    pub(crate) conversation: String,
    /// The line of the words said, where the tab could spell it.
    pub(crate) line: Option<String>,
}

/// A key the shell's keyboard hands a page (`web/src/shell/keyboard.ts`'s `KeyTarget`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, FromJson, TS)]
pub enum KeyKind {
    Move,
    /// `l`, Enter: what the cursor is on opened.
    Open,
    Close,
    Act,
    Undo,
    Redo,
    Search,
    Add,
    /// Escape, which the page takes only while it has something to close.
    Escape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(tag = "type")]
pub enum Keyed {
    Move {
        by: i32,
    },
    Open,
    Close,
    Act {
        name: ActName,
    },
    /// Undo the last event of what the cursor is on.
    Undo,
    Redo,
    Search,
    Add,
    Escape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ActName {
    Done,
    Tend,
    Cancel,
    Reopen,
    Confirm,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Body {
    Empty {},
    /// `POST /api/devices/ask`.
    Device(suzatary_api::wire::DeviceAsked),
}

/// A reading the tab keeps of its own, which no GET answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Local {
    /// `null` when the browser answers nothing.
    Device,
    /// Every proposal as this device's Inbox stands (`InboxProposalsPayload`).
    Proposals,
    /// What a page opens the Inbox's shared part with (`suzatary_taps::opening::Opening`), given again each time
    /// that the box moves.
    Inbox,
    /// As the box last folded it (`FoldPayload`).
    Decisions {
        chain: String,
    },
    /// Newest first (`ConversationsPayload`).
    Conversations,
    /// The conversations whose answer is being written (`Vec<String>`).
    Answering,
    Search {
        q: String,
    },
    /// The newest `pages` pages of rounds carrying every topic of `chosen` (`StreamRead`).
    Stream {
        /// Each topic once, sorted.
        chosen: Vec<String>,
        pages: u32,
    },
    /// Grouped into rounds (`Windowed`).
    Window {
        id: String,
        window: Window,
    },
    /// The box's drawing of these proposals (`DrawnPayload`).
    Cards {
        conversation: String,
        indices: Vec<usize>,
    },
    /// The words of a message or a card as this tab kept them under `key`, else as the box says them
    /// (`Option<String>`): `null` while neither has them.
    Named {
        key: String,
        what: Nameable,
    },
    /// The open chain's rows as the tab's fold holds them (`Folded`), or `null` before one is read.
    Fold,
    /// What the box has not taken of this tab's open chain (`Unsent`).
    Unsent,
    /// The box's `WaitingPayload`, `null` before the shell heard it.
    Waiting,
    /// The names the shell's toast speaks of as late (`Vec<String>`).
    Late,
    /// A register of this device's by its key, `null` before one is kept.
    Kept {
        key: String,
    },
    /// The asks of the box this tab made, each as its latest asking stands in the asks store (`Asks`).
    Asks,
    /// The files this device holds for the box (`Uploads`).
    Uploads,
    /// A composer's unsent words (`Draft`).
    Draft {
        /// The conversation, or the new topic's key.
        id: String,
    },
    /// Any value, `null` before one is kept.
    Ui {
        key: String,
    },
    Scroll,
    /// How much of the window's foot the on-screen keyboard covers, in CSS pixels (`f64`).
    Inset,
    /// The window's chrome (`Chrome`).
    Chrome,
    /// The reference the secretary beside a page is about, none for the whole conversation (`Option<Reference>`).
    Subject,
    /// Where the box last came to rest: its offset (`Rested`).
    Rested,
    Route,
    /// What the shell tells of this device and its line to the box (`Facts`).
    Shell,
}

/// The window's chrome: the bar across the top, or at the foot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, FromJson, TS)]
pub(crate) enum Chrome {
    Wide,
    Phone,
}

/// What the box can say the words of, by the parts of the reference that name it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum Nameable {
    Mail { hash: String },
    Thread { id: String },
    Card { conversation: String, index: usize },
}

/// What each `Local` reading answers, by its case's name.
#[derive(TS)]
#[ts(rename_all = "PascalCase")]
#[allow(dead_code)]
pub(crate) struct LocalAnswers {
    device: Option<crate::settings::ThisDevice>,
    proposals: suzatary_topics::wire::topics::InboxProposalsPayload,
    decisions: suzatary_api::wire::FoldPayload,
    conversations: suzatary_topics::wire::topics::ConversationsPayload,
    answering: Vec<String>,
    search: suzatary_topics::wire::topics::SearchPayload,
    stream: crate::answer::Dressed<crate::secretary::Streamed>,
    window: crate::conversation::Windowed,
    cards: suzatary_api::wire::DrawnPayload,
    #[ts(type = "unknown")]
    inbox: serde_json::Value,
    fold: Option<crate::held::Folded>,
    named: Option<String>,
    unsent: crate::held::Unsents,
    refused: Vec<suzatary_topics::wire::topics::Waiting>,
    waiting: Option<suzatary_api::wire::WaitingPayload>,
    late: Vec<String>,
    #[ts(type = "unknown")]
    kept: serde_json::Value,
    asks: crate::pending::Asks,
    draft: crate::composer::Read,
    uploads: crate::composer::Uploads,
    #[ts(type = "unknown")]
    ui: serde_json::Value,
    scroll: Scrolled,
    inset: f64,
    chrome: Chrome,
    subject: Option<String>,
    rested: crate::restore::Resting,
    route: crate::strip::Route,
    shell: Option<crate::facts::Facts>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum Register {
    /// `{"type": "Typed", "draft"}`, or `{"type": "Settled", "draft"}` over a conflict, the draft a
    /// [`crate::question::Question`].
    Draft {
        id: String,
    },
    Ui {
        key: String,
    },
    /// A register of this device's by its key, which its other tabs hear.
    Kept {
        key: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, FromJson, TS)]
pub(crate) struct Scrolled {
    pub(crate) by: Mover,
    pub(crate) at: Place,
}

/// Who moved the scroll; `Page` covers everything but the reader.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromJson, TS)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Mover {
    Reader,
    Page,
}

/// `Bottom` is where nothing the box shows is below.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Place {
    Bottom,
    Above,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Window {
    /// At least the core's own window.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) limit: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) from: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) before: Option<u32>,
    /// A reference every round it holds touches.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) about: Option<String>,
}

/// A write a page asks the tab to keep.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(tag = "type")]
pub(crate) enum Act {
    /// The act the device keeps under this row of its journal, dropped before it is written.
    LetGoRow { row: String },
    Forget {
        fact: suzatary_memory::secretary::memory::FactId,
    },
    /// A summary and every one above it, written again from the owner's lines.
    Retract { node: String },
    /// A watch on expected mail, closed.
    CancelWatch { watch: String },
    /// A todo, by its reference, for which the box files the coding-session card.
    Build { todo: String },
    /// A stored secret, by its handle, for which the box files the card asking for a new value.
    Replace { handle: String },
    /// This phone's push token, which the box keeps beside this device's key. The page holds its
    /// SHA-256 alone; the shell holds the token.
    Register { digest: String },
    /// A change of a todo, kept and spelled by the tab's core from the replica, answered as
    /// [`Written`].
    Write {
        chain: String,
        when: When,
        write: TodoWrite,
        /// How long the device keeps it before it is written, in which `LetGoRow` drops it.
        hold_ms: u32,
    },
    /// Sealed into the tab's replica of the topic store.
    Topic { write: TopicWrite },
}

/// The moment an act is said to have happened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(tag = "type")]
pub(crate) enum When {
    /// The moment it is sealed.
    Now,
    At {
        at: String,
    },
}

/// A proposal as its card saw it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
pub struct AskedCard {
    #[serde(flatten)]
    pub(crate) key: crate::card::Key,
    /// The filed proposal, which a sealed tap names.
    #[ts(type = "string")]
    pub(crate) proposal: ProposalId,
}

/// What only the tab can add to an answer: the page holds neither the value nor the key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Proof {
    /// The value, sealed for the box alone.
    Value { secret: Secret },
    /// This device's own signature that `key` writes as `writes_as`.
    Vouch { writes_as: String, key: String },
}

/// The value a typed answer carries, which the page never holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Secret {
    /// The field marked `data-field`, read at the act. The tab forgets the value once it is
    /// sent, or keeps it under `keep` until it is sent again, forgotten, or the page is left.
    Field { field: String, keep: Option<String> },
    /// The value kept under `kept`, sent once more and forgotten.
    Kept { kept: String },
}

/// A write kept: sealed into the tab's replica, which hands it to the box. A write the tab could
/// not keep is a refusal in words.
#[derive(Debug, Clone, PartialEq, Eq, FromJson)]
pub(crate) struct Kept {}

/// A change of a todo kept: `row` names it in the device's journal, and `todo` is the todo the core spelled it about, where it
/// spelled one by now. A held change is spelled when its hold ends, and one of a chain with no first copy here when that copy
/// lands.
#[derive(Debug, Clone, PartialEq, Eq, FromJson)]
pub(crate) struct Written {
    pub(crate) row: String,
    #[serde(default)]
    pub(crate) todo: Option<String>,
}

#[cfg(test)]
impl Context {
    /// A writer's page.
    pub(crate) fn writer(keys: Keys) -> Context {
        Context {
            gate: Gate::Writes,
            reach: Reach::Writes,
            offsets: Vec::new(),
            keys,
            opens: Opens::Over,
            clock: None,
            actor: None,
        }
    }
}
