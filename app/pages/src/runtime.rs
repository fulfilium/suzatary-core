//! What this application adds to `prosopon`'s vocabulary: a page's context, its host's effects (`AppEffect`),
//! its readings (`Local`) and keys.

use prodrome_json::FromJson;
use prosopon::{Never, Slot};
use serde::Serialize;
use ts_rs::TS;
use viewtree::asks::Handle;
use viewtree::{Beside, Subs, Text};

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

/// A refusal drawn under its field, said to a screen reader at once: the field's own words are not a live region.
pub(crate) fn alert<A>(words: String) -> Effect<A> {
    Effect::Announce {
        words,
        politeness: prosopon::Politeness::Assertive,
    }
}

pub type Input<H, A, S = Never, B = Text> = prosopon::Input<Context, H, A, S, B>;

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
    Keep {
        register: Register,
        #[ts(type = "unknown")]
        value: serde_json::Value,
    },
    /// Pull every store now.
    Sync,
    /// A write kept in the tab's replica of its store, answered once with `Kept`.
    Act {
        ask: A,
        act: Act,
        /// The page never holds the value a typed answer carries.
        secret: Secret,
    },
    /// This device's signature of the registration of `key` for `actor`.
    Endorse { ask: A, actor: String, key: String },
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
    Undoable {
        ask: A,
        words: String,
        lasts_ms: u64,
    },
    /// Let this page go, then give the page below it this key.
    Press { key: Keyed },
    /// Put the box where its page was kept.
    Restore { lands: Lands },
}

impl<A, B> prosopon::Asks<A, B> for AppEffect<A> {
    type Mapped = AppEffect<B>;

    fn map(self, f: &mut impl FnMut(A) -> B) -> AppEffect<B> {
        match self {
            AppEffect::AgainWindow { id, window } => AppEffect::AgainWindow { id, window },
            AppEffect::NewKey { ask } => AppEffect::NewKey { ask: f(ask) },
            AppEffect::Keep { register, value } => AppEffect::Keep { register, value },
            AppEffect::Sync => AppEffect::Sync,
            AppEffect::Act { ask, act, secret } => AppEffect::Act {
                ask: f(ask),
                act,
                secret,
            },
            AppEffect::Endorse { ask, actor, key } => AppEffect::Endorse {
                ask: f(ask),
                actor,
                key,
            },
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
            AppEffect::Press { key } => AppEffect::Press { key },
            AppEffect::Restore { lands } => AppEffect::Restore { lands },
        }
    }
}

/// A question the core in the tab's worker answers (`web/src/stores/questions.ts`).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum Core {
    /// The chain's fold, as the page asks it on opening.
    Fold,
    /// A chain's reading at an instant (`Read`).
    Reading { chain: String, at: String },
    /// The list's tree of `members`, grouped `by` (`groups`, `urgency` or `flat`).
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
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub(crate) struct Placed {
    pub(crate) todo: String,
    pub(crate) title: String,
    /// The constructor that draws it: with its spec, what it is.
    pub(crate) kind: String,
    pub(crate) worth: PlacedWorth,
    /// Its candidate specs, as the wire prints a term.
    #[ts(type = "Array<unknown>")]
    pub(crate) specs: Vec<serde_json::Value>,
    /// The situations it moves, which the tree stands it under.
    pub(crate) moves: Vec<String>,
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
    /// Where the box last came to rest: its offset (`Rested`).
    Rested,
    Route,
}

/// What the box can say the words of, by the parts of the reference that name it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Nameable {
    Mail { hash: String },
    Thread { id: String },
    Card { conversation: String, index: usize },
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
    rested: crate::restore::Resting,
    route: crate::needsyou::Route,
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
    Answer {
        at: Asked,
        answer: Answering,
        hold_ms: u32,
    },
    /// A decision the device keeps and could not write, dropped by the person.
    LetGo { at: Asked },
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
    /// A todo attached to a group or detached from it, spelled and sealed likewise.
    Membership {
        chain: String,
        membership: Box<suzatary_api::wire::Membership>,
    },
    /// A situation's level, spelled and sealed likewise.
    Level {
        chain: String,
        level: Box<suzatary_api::wire::Levelled>,
    },
    /// A todo's moves, spelled and sealed likewise.
    Moves {
        chain: String,
        moves: Box<suzatary_api::wire::Moved>,
    },
    /// A todo's lifecycle event, spelled by the tab's core and sealed onto the chain's replica.
    Lifecycle {
        chain: String,
        todo: String,
        kind: Lifecycle,
        note: String,
    },
    /// A new todo, spelled by the tab's core from the replica and sealed onto it; answered as
    /// [`Added`].
    Add {
        chain: String,
        todo: Box<suzatary_api::wire::NewTodo>,
    },
    /// A change to a todo, spelled and sealed likewise.
    Update {
        chain: String,
        update: Box<suzatary_api::wire::UpdateTodo>,
    },
    /// A todo's last event confirmed, undone or redone, spelled and sealed likewise.
    Revise {
        chain: String,
        todo: String,
        how: Revision,
    },
    /// Sealed into the tab's replica of the topic store.
    Topic { write: TopicWrite },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(tag = "type")]
pub(crate) enum Revision {
    /// Take the latest unconfirmed record as this login's own.
    Confirm {
        note: String,
    },
    Undo,
    Redo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, FromJson, TS)]
pub(crate) enum Lifecycle {
    Completed,
    Tended,
    Cancelled,
    Reopened,
}

/// A proposal as its card saw it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, FromJson, TS)]
pub(crate) struct Asked {
    pub(crate) conversation: String,
    pub(crate) index: u32,
    /// The filed proposal, which a sealed tap names.
    pub(crate) proposal: String,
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

/// A write kept: sealed into the tab's replica, which hands it to the box. A write the tab could
/// not keep is a refusal in words.
#[derive(Debug, Clone, PartialEq, Eq, FromJson)]
pub(crate) struct Kept {}

/// A new todo kept, under the id the tab's core spelled.
#[derive(Debug, Clone, PartialEq, Eq, FromJson)]
pub(crate) struct Added {
    pub(crate) todo: String,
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

/// What the box owes back after a person's act, so that its answer shows at once and is never held
/// behind the updates line.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Due {
    /// The act's landing in the fold, or the return of an undo.
    Landing,
    /// The box's refusal of the act, if it refuses.
    Refusal,
    /// The box's prices of what the act changed, read again once it landed.
    Priced,
    /// The todo's return to the open list, if the box refuses its completion: a fold that
    /// shows it open again.
    Return(String),
    /// The reading asked as `at`, which a person's step caused.
    Read(String),
    /// The tree asked as `n`, drawn from a reading the person's step let through.
    Drawn(u32),
    /// The card's own standing, which an answer on it changes: the one reading of it after the answer.
    Standing,
    /// The person's Undo on the notice that offered it, which takes the answer back.
    Undo,
    /// The box's own verdict on an answer it carried out: a send that went, failed or stopped.
    Verdict,
    /// The answer on its way to the box: the device's post of it.
    Posting,
    /// The box's taking of the answer it was posted.
    Taken,
    /// The box's list of what waits, read again once the answer changed it.
    Waits,
    /// The box's list of proposals, read again once the answer changed it.
    Proposed,
    /// The round a question opened, once the box has no more to say in it.
    Answer,
    /// The box's answer that it took a new todo, which the person's Add asked for.
    Added,
}

/// The causes an effect owes: a person's act owes its landing and its possible refusal, and a
/// todo's act also the todo's return; nothing else the page sends owes one.
pub(crate) fn owes<A>(effect: &Effect<A>) -> Vec<Due> {
    let prosopon::Effect::Other(AppEffect::Act { act, .. }) = effect else {
        return Vec::new();
    };
    let mut due = vec![Due::Landing, Due::Refusal, Due::Priced];
    if let Act::Lifecycle { todo, .. } | Act::Revise { todo, .. } = act {
        due.push(Due::Return(todo.clone()));
    }
    due
}
