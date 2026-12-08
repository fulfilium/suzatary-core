//! What this application adds to `prosopon`'s vocabulary: the context its host hands a page, the
//! effects only its host performs (`AppEffect`), the readings its host keeps of its own (`Local`) and the
//! keys its keyboard hands over. The aliases fix `prosopon`'s parameters to them.

use prodrome_json::FromJson;
use prosopon::{Never, Slot};
use serde::Serialize;
use ts_rs::TS;
use viewtree::asks::Handle;
use viewtree::{Beside, Subs, Text};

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
    /// This deployment's categories, in its order.
    pub categories: Vec<String>,
    /// How many seconds this device's clock reads ahead of the box's (behind where negative), as
    /// the last answer said; none before any did.
    #[ts(type = "number | null")]
    pub clock: Option<i64>,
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

/// The shell's setting for capture of its window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(rename_all = "snake_case")]
pub enum Screenshots {
    Allowed,
    Blocked,
}

/// What a page asks the host to do once: `prosopon`'s effects and this application's own.
pub type Effect<A> = prosopon::Effect<A, Body, AppEffect<A>>;

/// What the host tells a page, with this application's context.
pub type Input<H, A, S = Never, B = Text> = prosopon::Input<Context, H, A, S, B>;

/// A page's flags: this application's context, and where the page was opened.
pub type Opened<A> = prosopon::Opened<Context, A>;

/// An input as the host prints it, each ask a handle.
pub type Wire = Input<Handle, Handle, Handle, Beside>;

/// What a page listens to.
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
    Keep {
        register: Register,
        #[ts(type = "unknown")]
        value: serde_json::Value,
    },
    /// Pull every store now.
    Sync,
    /// An intent, held until a reading of the replicas holds it, answered once with an `Outcome`.
    Act {
        ask: A,
        act: Act,
        /// The page never holds the value a typed answer carries.
        secret: Secret,
        told: Told,
    },
    /// This device's signature of the registration of `key` for `actor`.
    Endorse { ask: A, actor: String, key: String },
    /// A question for the core in the tab's worker, answered once as [`Input::Answered`].
    Core { ask: A, question: Core },
    /// Write the open chain's replica over from the box, dropping exactly the unsent objects named.
    Reset { losses: Vec<String> },
    /// Ask the Android shell to allow or block capture of its window.
    Screenshots { to: Screenshots },
    /// Let this page go, then give the page below it this key.
    Press { key: Keyed },
}

impl<A, B> prosopon::Asks<A, B> for AppEffect<A> {
    type Mapped = AppEffect<B>;

    fn map(self, f: &mut impl FnMut(A) -> B) -> AppEffect<B> {
        match self {
            AppEffect::AgainWindow { id, window } => AppEffect::AgainWindow { id, window },
            AppEffect::NewKey { ask } => AppEffect::NewKey { ask: f(ask) },
            AppEffect::Keep { register, value } => AppEffect::Keep { register, value },
            AppEffect::Sync => AppEffect::Sync,
            AppEffect::Act {
                ask,
                act,
                secret,
                told,
            } => AppEffect::Act {
                ask: f(ask),
                act,
                secret,
                told,
            },
            AppEffect::Endorse { ask, actor, key } => AppEffect::Endorse {
                ask: f(ask),
                actor,
                key,
            },
            AppEffect::Core { ask, question } => AppEffect::Core {
                ask: f(ask),
                question,
            },
            AppEffect::Reset { losses } => AppEffect::Reset { losses },
            AppEffect::Screenshots { to } => AppEffect::Screenshots { to },
            AppEffect::Press { key } => AppEffect::Press { key },
        }
    }
}

/// A question the core in the tab's worker answers (`web/src/stores/questions.ts`).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum Core {
    /// A chain's reading at an instant (`Read`).
    Reading { chain: String, at: String },
    /// The list's tree of `members`, grouped `by` (`category`, `urgency` or `flat`).
    Tree {
        basis: Basis,
        members: Vec<Placed>,
        by: String,
    },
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
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub(crate) struct Placed {
    pub(crate) todo: String,
    pub(crate) title: String,
    pub(crate) category: String,
    pub(crate) worth: PlacedWorth,
    /// Its candidate specs, as the wire prints a term.
    #[ts(type = "Array<unknown>")]
    pub(crate) specs: Vec<serde_json::Value>,
}

/// A placed todo's own standing: a number or `∅` (`None`), on a loop, or a function that does
/// not link.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum PlacedWorth {
    Value { v: Option<f64> },
    OnLoop,
    Unlinked,
}

/// What prices a term: a reading the worker keeps, or the box's rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum Basis {
    /// A reading, by the name the worker answered it under.
    Fold {
        #[ts(type = "unknown")]
        reading: serde_json::Value,
    },
    /// The rows: each todo a flat term of its row's value, or `absent`.
    Rows {
        at: String,
        #[ts(type = "Record<string, unknown>")]
        functions: std::collections::BTreeMap<String, serde_json::Value>,
    },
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

/// When an act's answer reaches the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub(crate) enum Told {
    Answered,
    /// Once the tab's reading holds it or says the box did not.
    Held,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Body {
    Empty {},
    Key(suzatary_api::wire::KeyAsked),
    Pair(suzatary_api::wire::Pairing),
    /// `POST /api/secretary/conversations` and `…/title`.
    Upload(suzatary_api::wire::Uploading),
    /// `POST /api/<chain>/author`: an event the box prints.
    Author(suzatary_api::wire::Authoring),
}

/// A reading the tab keeps of its own, which no GET answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Local {
    /// `null` when the browser answers nothing.
    Device,
    /// Priced through every chain the tab holds (`InboxRead`).
    Proposals,
    /// As the box last folded it (`FoldPayload`).
    Decisions {
        chain: String,
    },
    /// Newest first (`ConversationsPayload`).
    Conversations,
    Search {
        q: String,
    },
    /// The newest `pages` pages of rounds carrying every topic of `chosen` (`StreamRead`).
    Stream {
        /// Each topic once, sorted.
        chosen: Vec<String>,
        pages: u32,
    },
    /// Grouped into rounds on the owner's days (`Windowed`).
    Window {
        id: String,
        window: Window,
    },
    /// The box's drawing of these proposals (`DrawnPayload`).
    Cards {
        conversation: String,
        indices: Vec<usize>,
    },
    /// The open chain's rows as the tab's fold holds them (`Folded`), or `null` before one is read.
    Fold,
    /// What the box has not taken of this tab's open chain (`Unsent`).
    Unsent,
    /// The box's `WaitingPayload`, `null` before the shell heard it.
    Waiting,
    /// A register of this device's by its key, `null` before one is kept.
    Kept {
        key: String,
    },
    /// What this tab asked and the replicas do not hold yet (`Intents`).
    Intents,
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
    Route,
}

/// What each `Local` reading answers, by its case's name.
#[derive(TS)]
#[ts(rename_all = "PascalCase")]
#[allow(dead_code)]
pub struct LocalAnswers {
    device: Option<crate::settings::Device>,
    proposals: crate::waiting::InboxRead,
    decisions: suzatary_api::wire::FoldPayload,
    conversations: suzatary_topics::wire::topics::ConversationsPayload,
    search: suzatary_topics::wire::topics::SearchPayload,
    stream: crate::answer::Dressed<crate::secretary::Streamed>,
    window: crate::conversation::Windowed,
    cards: suzatary_api::wire::DrawnPayload,
    fold: Option<crate::held::Folded>,
    unsent: crate::held::Unsents,
    refused: Vec<suzatary_topics::wire::topics::Waiting>,
    waiting: Option<suzatary_api::wire::WaitingPayload>,
    #[ts(type = "unknown")]
    kept: serde_json::Value,
    intents: crate::intents::Intents,
    draft: crate::composer::Read,
    #[ts(type = "unknown")]
    ui: serde_json::Value,
    scroll: Scrolled,
    route: crate::needsyou::Route,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum Register {
    /// `{"type": "Typed", "text"}`, or `{"type": "Settled", "text"}` over a conflict.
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
pub struct Scrolled {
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

/// `Bottom` is within a screen of the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromJson, TS)]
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

/// An act as the tab's set of intents names it (`web/src/stores/asks.ts`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(tag = "type")]
pub(crate) enum Act {
    Answer {
        at: Asked,
        answer: Answering,
    },
    Rename {
        conversation: String,
        title: String,
    },
    Forget {
        fact: suzatary_memory::secretary::memory::FactId,
    },
    /// A summary and every one above it, written again from the owner's lines.
    Retract {
        node: String,
    },
    /// A watch on expected mail, closed.
    CancelWatch {
        watch: String,
    },
    /// A todo, by its reference, for which the box files the coding-session card.
    Build {
        todo: String,
    },
    /// An event the box printed (`POST …/author`), sealed onto a chain's replica.
    Seal {
        chain: String,
        event: String,
    },
    /// A todo's lifecycle event, spelled by the tab's core and sealed onto the chain's replica.
    Lifecycle {
        chain: String,
        todo: String,
        kind: Lifecycle,
        note: String,
    },
    /// Sealed into the tab's replica of the topic store.
    Topic {
        write: TopicWrite,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, FromJson, TS)]
pub(crate) enum Lifecycle {
    Completed,
    Tended,
    Cancelled,
    Reopened,
}

/// A proposal as its card saw it: `from` is its signature then.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, FromJson, TS)]
pub(crate) struct Asked {
    pub(crate) conversation: String,
    pub(crate) index: u32,
    /// The filed proposal, which a sealed tap names.
    pub(crate) proposal: String,
    pub(crate) from: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(tag = "type")]
pub(crate) enum Answering {
    Tap {
        note: String,
        always: bool,
        #[serde(skip_serializing_if = "Option::is_none", default)]
        #[ts(optional)]
        endorsement: Option<Endorsement>,
    },
    Dismiss {
        reason: String,
    },
    Drop {
        reason: String,
    },
    /// The tap of the card's fix.
    Fix,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub(crate) struct Endorsement {
    pub(crate) key: String,
    pub(crate) signature: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(tag = "type")]
pub enum TopicWrite {
    Add { target: String, topic: String },
    Remove { target: String, topic: String },
    Rename { from: String, to: String },
}

/// The value a typed answer carries, which the page never holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum Secret {
    None,
    /// The field marked `data-field`, read at the act and kept by the tab under `keep`.
    Field {
        field: String,
        keep: String,
    },
    /// The value kept under `kept`, sent once more and let go.
    Kept {
        kept: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
#[serde(tag = "type")]
pub enum Outcome {
    Already,
    Answered { answer: Said, held: bool },
}

/// `intents.Answer`.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
#[serde(tag = "type")]
pub(crate) enum Said {
    Taken,
    Refused {
        e: String,
    },
    /// No answer came: it may or may not have reached the box.
    Lost {
        e: String,
    },
}

#[cfg(test)]
impl Context {
    /// A writer's page on a deployment with no categories.
    pub(crate) fn writer(keys: Keys) -> Context {
        Context {
            gate: Gate::Writes,
            reach: Reach::Writes,
            offsets: Vec::new(),
            keys,
            opens: Opens::Over,
            categories: Vec::new(),
            clock: None,
        }
    }
}
