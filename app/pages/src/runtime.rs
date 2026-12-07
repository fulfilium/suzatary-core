//! The effects a page's `update` returns, as data the host (`web/src/pages/program.ts`) performs,
//! and the inputs the host answers with, each tagged with the page's own `Ask`.

use std::collections::BTreeSet;

use prodrome_json::{At, Claimed, FromJson, FromMembers, Obj, Refused, View};
use serde::Serialize;
use ts_rs::TS;
use viewtree::Subs;
use viewtree::asks::{Handle, Kinded};
use viewtree::kit::Reading;
use viewtree::wire::{members, tagged};
pub use viewtree::{Answer, Beside, Scroll, Text};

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

/// What a page asks the host to do once; `A` names the asks.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Effect<A> {
    Again {
        path: String,
    },
    /// The window read again, as a reader that has just come reads it.
    AgainWindow {
        id: String,
        window: Window,
    },
    /// HTML the box rendered, kept under its block's key.
    Rendered {
        pairs: Vec<(String, String)>,
    },
    Get {
        ask: A,
        path: String,
    },
    Post {
        ask: A,
        path: String,
        #[ts(type = "unknown")]
        body: Body,
    },
    /// Put a new key in this device's place, answered with `null`.
    NewKey {
        ask: A,
    },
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
    Endorse {
        ask: A,
        actor: String,
        key: String,
    },
    /// Answered with the instant in epoch ms, `after` ms from now.
    Timer {
        ask: A,
        after: u32,
    },
    /// Focus the field marked `data-field` after this step's patches, caret at the end.
    Focus {
        field: String,
    },
    /// Applied in the frame after this step's patches, unless the reader moved it since.
    Scroll {
        to: Scroll,
    },
    Copy {
        text: String,
    },
    Go {
        href: String,
    },
    /// Leave the app for a path the box serves, as a document load.
    Leave {
        href: String,
    },
    /// Go in place of this page, so Back skips it.
    Replace {
        href: String,
    },
    Back {
        fallback: String,
    },
    Toast {
        words: String,
    },
    /// A toast with one button, whose press answers `ask` with `null`.
    Offer {
        words: String,
        label: String,
        ask: A,
    },
    /// A question for the core in the tab's worker, answered once as [`Input::Answered`].
    Core {
        ask: A,
        question: Core,
    },
    /// Write the open chain's replica over from the box, dropping exactly the unsent objects named.
    Reset {
        losses: Vec<String>,
    },
    /// A performance mark, after the layout of this step's patches.
    Mark {
        name: String,
    },
    /// Let this page's tile go.
    Release,
    /// Ask the Android shell to allow or block capture of its window.
    Screenshots {
        to: Screenshots,
    },
    /// Let this page go, then give the page below it this key.
    Press {
        key: Keyed,
    },
}

impl<A> Effect<A> {
    /// The effect with each ask `f` names.
    pub fn map<B>(self, mut f: impl FnMut(A) -> B) -> Effect<B> {
        match self {
            Effect::Again { path } => Effect::Again { path },
            Effect::AgainWindow { id, window } => Effect::AgainWindow { id, window },
            Effect::Rendered { pairs } => Effect::Rendered { pairs },
            Effect::Get { ask, path } => Effect::Get { ask: f(ask), path },
            Effect::Post { ask, path, body } => Effect::Post {
                ask: f(ask),
                path,
                body,
            },
            Effect::NewKey { ask } => Effect::NewKey { ask: f(ask) },
            Effect::Keep { register, value } => Effect::Keep { register, value },
            Effect::Sync => Effect::Sync,
            Effect::Act {
                ask,
                act,
                secret,
                told,
            } => Effect::Act {
                ask: f(ask),
                act,
                secret,
                told,
            },
            Effect::Endorse { ask, actor, key } => Effect::Endorse {
                ask: f(ask),
                actor,
                key,
            },
            Effect::Timer { ask, after } => Effect::Timer { ask: f(ask), after },
            Effect::Focus { field } => Effect::Focus { field },
            Effect::Scroll { to } => Effect::Scroll { to },
            Effect::Copy { text } => Effect::Copy { text },
            Effect::Go { href } => Effect::Go { href },
            Effect::Leave { href } => Effect::Leave { href },
            Effect::Replace { href } => Effect::Replace { href },
            Effect::Back { fallback } => Effect::Back { fallback },
            Effect::Toast { words } => Effect::Toast { words },
            Effect::Offer { words, label, ask } => Effect::Offer {
                words,
                label,
                ask: f(ask),
            },
            Effect::Core { ask, question } => Effect::Core {
                ask: f(ask),
                question,
            },
            Effect::Reset { losses } => Effect::Reset { losses },
            Effect::Mark { name } => Effect::Mark { name },
            Effect::Release => Effect::Release,
            Effect::Screenshots { to } => Effect::Screenshots { to },
            Effect::Press { key } => Effect::Press { key },
        }
    }
}

/// The shell's setting for capture of its window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(rename_all = "snake_case")]
pub enum Screenshots {
    Allowed,
    Blocked,
}

/// A page's name for a source, and for each ask it makes of the host; the case is the input the
/// ask comes back as. The host names it by a [`Handle`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot<H, A, S = Never> {
    Held(H),
    Asked(A),
    Streamed(S),
}

impl<H, A, S> Slot<H, A, S> {
    fn held(self) -> Option<H> {
        match self {
            Slot::Held(h) => Some(h),
            Slot::Asked(_) | Slot::Streamed(_) => None,
        }
    }

    fn asked(self) -> Option<A> {
        match self {
            Slot::Asked(a) => Some(a),
            Slot::Held(_) | Slot::Streamed(_) => None,
        }
    }

    fn streamed(self) -> Option<S> {
        match self {
            Slot::Streamed(s) => Some(s),
            Slot::Held(_) | Slot::Asked(_) => None,
        }
    }
}

impl<H: Kinded, A: Kinded, S: Kinded> Kinded for Slot<H, A, S> {
    fn kind(&self) -> &'static str {
        match self {
            Slot::Held(h) => h.kind(),
            Slot::Asked(a) => a.kind(),
            Slot::Streamed(s) => s.kind(),
        }
    }
}

impl Kinded for Never {
    fn kind(&self) -> &'static str {
        match *self {}
    }
}

/// The effect as the host reads it: each ask as the handle `ask` gives its slot.
pub fn told<H, A, S>(
    effect: Effect<A>,
    mut ask: impl FnMut(Slot<H, A, S>) -> Handle,
) -> Effect<Handle> {
    effect.map(|a| ask(Slot::Asked(a)))
}

/// What a page listens to; equal sources are one listener.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Sub {
    /// `Input::Held` whenever the GET of `path` moves.
    Hold {
        path: String,
    },
    Watch {
        local: Local,
    },
    /// `Input::Heard` for each frame, `Opened` and `Lost`.
    Stream {
        path: String,
    },
    /// `Input::Heard` with a [`Keyed`] for each key pressed.
    Keys {
        keys: BTreeSet<KeyKind>,
    },
    /// `Input::Answered` once at `instant`, epoch ms.
    At {
        #[ts(type = "number")]
        instant: i64,
    },
    /// `Input::Answered` at every animation frame.
    Frames,
}

/// The sources of a page at one model.
pub(crate) type Listening<H, A, S = Never> = Subs<Slot<H, A, S>, Sub>;

/// A source and the slot it is named by; each constructor pairs the slot case its source makes.
pub(crate) type Listens<H, A, S = Never> = (Slot<H, A, S>, Sub);

#[must_use]
pub(crate) fn hold<H, A, S>(ask: H, path: String) -> Listens<H, A, S> {
    (Slot::Held(ask), Sub::Hold { path })
}

#[must_use]
pub(crate) fn watch<H, A, S>(ask: H, local: Local) -> Listens<H, A, S> {
    (Slot::Held(ask), Sub::Watch { local })
}

#[must_use]
pub(crate) fn stream<H, A, S>(ask: S, path: String) -> Listens<H, A, S> {
    (Slot::Streamed(ask), Sub::Stream { path })
}

#[must_use]
pub(crate) fn keys<H, A, S>(ask: S, keys: BTreeSet<KeyKind>) -> Listens<H, A, S> {
    (Slot::Streamed(ask), Sub::Keys { keys })
}

#[must_use]
pub(crate) fn at<H, A, S>(ask: A, instant: i64) -> Listens<H, A, S> {
    (Slot::Asked(ask), Sub::At { instant })
}

#[must_use]
pub(crate) fn frames<H, A, S>(ask: A) -> Listens<H, A, S> {
    (Slot::Asked(ask), Sub::Frames)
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
pub(crate) enum KeyKind {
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
    /// `POST /api/<chain>/todo/<id>/build`, which reads no field.
    Build {},
}

/// A reading the tab keeps of its own, which no GET answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum Local {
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
pub(crate) struct Window {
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
    /// The words of these lines, by name.
    Erase {
        conversation: String,
        lines: Vec<String>,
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
    Acknowledge,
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

/// The `A` of a page that asks nothing once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, FromJson, TS)]
pub enum Never {}

/// Whether a held question's answer may be behind the box.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
pub struct Behind {
    /// Why the last ask failed, or `None` while one is long on its way.
    pub why: Option<String>,
    /// Epoch milliseconds.
    #[ts(type = "number")]
    pub since: i64,
}

#[derive(Debug, Clone, TS)]
#[ts(tag = "type", concrete(B = Text))]
pub enum Input<H, A, S = Never, B = Text> {
    Context(Context),
    Held {
        ask: H,
        reading: Reading<Answer<B>>,
        behind: Option<Behind>,
    },
    Answered {
        ask: A,
        answer: Answer<B>,
    },
    Heard {
        ask: S,
        frame: String,
    },
    Opened {
        ask: S,
    },
    /// The stream gave up after its tries, until the network may be back.
    Lost {
        ask: S,
    },
}

impl<H: FromJson, A: FromJson, S: FromJson, B: FromJson> FromJson for Input<H, A, S, B> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        let (object, tag) = tagged(at)?;
        match tag {
            "Context" => {
                let claimed = Claimed::Also(&["type"], &Claimed::Empty);
                Context::read_in(object, View::Whole(claimed)).map(Input::Context)
            }
            "Held" => {
                let [ask, reading, behind] = members(object, &["ask", "reading", "behind"])?;
                Ok(Input::Held {
                    ask: object.get(ask, "ask")?,
                    reading: object.get(reading, "reading")?,
                    behind: object.get(behind, "behind")?,
                })
            }
            "Answered" => {
                let [ask, answer] = members(object, &["ask", "answer"])?;
                Ok(Input::Answered {
                    ask: object.get(ask, "ask")?,
                    answer: object.get(answer, "answer")?,
                })
            }
            "Heard" => {
                let [ask, frame] = members(object, &["ask", "frame"])?;
                Ok(Input::Heard {
                    ask: object.get(ask, "ask")?,
                    frame: object.get(frame, "frame")?,
                })
            }
            "Opened" => {
                let [ask] = members(object, &["ask"])?;
                Ok(Input::Opened {
                    ask: object.get(ask, "ask")?,
                })
            }
            "Lost" => {
                let [ask] = members(object, &["ask"])?;
                Ok(Input::Lost {
                    ask: object.get(ask, "ask")?,
                })
            }
            other => Err(Obj::unknown_tag(
                "type",
                other,
                &["Context", "Held", "Answered", "Heard", "Opened", "Lost"],
            )),
        }
    }
}

impl<B> Input<Handle, Handle, Handle, B> {
    /// The input with the asks the host named by handle: none if `ask` knows no ask of the case
    /// that its handle names.
    pub fn resolve<H, A, S>(
        self,
        ask: impl FnOnce(Handle) -> Option<Slot<H, A, S>>,
    ) -> Option<Input<H, A, S, B>> {
        Some(match self {
            Input::Context(context) => Input::Context(context),
            Input::Held {
                ask: handle,
                reading,
                behind,
            } => Input::Held {
                ask: ask(handle)?.held()?,
                reading,
                behind,
            },
            Input::Answered {
                ask: handle,
                answer,
            } => Input::Answered {
                ask: ask(handle)?.asked()?,
                answer,
            },
            Input::Heard { ask: handle, frame } => Input::Heard {
                ask: ask(handle)?.streamed()?,
                frame,
            },
            Input::Opened { ask: handle } => Input::Opened {
                ask: ask(handle)?.streamed()?,
            },
            Input::Lost { ask: handle } => Input::Lost {
                ask: ask(handle)?.streamed()?,
            },
        })
    }
}

impl<H, A, S> Input<H, A, S, Beside> {
    /// The input as a page reads it; it carries no answer's body.
    #[must_use]
    pub fn bare(self) -> Input<H, A, S> {
        fn refused(a: Answer<Beside>) -> Answer {
            match a {
                Answer::Done { body } => match body {},
                Answer::Refused { status, words } => Answer::Refused { status, words },
            }
        }
        match self {
            Input::Context(c) => Input::Context(c),
            Input::Held {
                ask,
                reading,
                behind,
            } => Input::Held {
                ask,
                reading: reading.map(refused),
                behind,
            },
            Input::Answered { ask, answer } => Input::Answered {
                ask,
                answer: refused(answer),
            },
            Input::Heard { ask, frame } => Input::Heard { ask, frame },
            Input::Opened { ask } => Input::Opened { ask },
            Input::Lost { ask } => Input::Lost { ask },
        }
    }
}

/// An input as the host prints it, each ask a handle.
pub type Wire = Input<Handle, Handle, Handle, Beside>;

/// An input whose answer the host hands over beside it as JSON text (`Hosted::reply`): a held
/// reading's, or a one-time ask's.
#[derive(Debug, Clone, TS)]
#[ts(tag = "type")]
pub enum Reply<H, A> {
    Held { ask: H, behind: Option<Behind> },
    Answered { ask: A },
}

/// A reply as the host prints it, each ask a handle.
pub type Replied = Reply<Handle, Handle>;

impl<H: FromJson, A: FromJson> FromJson for Reply<H, A> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        let (object, tag) = tagged(at)?;
        match tag {
            "Held" => {
                let [ask, behind] = members(object, &["ask", "behind"])?;
                Ok(Reply::Held {
                    ask: object.get(ask, "ask")?,
                    behind: object.get(behind, "behind")?,
                })
            }
            "Answered" => {
                let [ask] = members(object, &["ask"])?;
                Ok(Reply::Answered {
                    ask: object.get(ask, "ask")?,
                })
            }
            other => Err(Obj::unknown_tag("type", other, &["Held", "Answered"])),
        }
    }
}

impl Reply<Handle, Handle> {
    /// The reply with the ask the host named by handle, as [`Input::resolve`].
    pub fn resolve<H, A, S>(
        self,
        ask: impl FnOnce(Handle) -> Option<Slot<H, A, S>>,
    ) -> Option<Reply<H, A>> {
        Some(match self {
            Reply::Held {
                ask: handle,
                behind,
            } => Reply::Held {
                ask: ask(handle)?.held()?,
                behind,
            },
            Reply::Answered { ask: handle } => Reply::Answered {
                ask: ask(handle)?.asked()?,
            },
        })
    }
}

impl<H, A> Reply<H, A> {
    /// The input it is, with `text` as its answer's body.
    #[must_use]
    pub fn with<S>(self, text: Vec<u8>) -> Input<H, A, S> {
        let answer = Answer::Done {
            body: Text::of(text),
        };
        match self {
            Reply::Held { ask, behind } => Input::Held {
                ask,
                reading: Reading::Val { v: answer },
                behind,
            },
            Reply::Answered { ask } => Input::Answered { ask, answer },
        }
    }
}

/// A refusal, or an answer of another shape, is an error in its words.
#[must_use]
pub(crate) fn read<T: FromJson>(r: Reading<Answer>) -> Reading<T> {
    match r {
        Reading::Loading => Reading::Loading,
        Reading::Error { e } => Reading::Error { e },
        Reading::Val { v } => match answered(v) {
            Ok(v) => Reading::Val { v },
            Err(e) => Reading::Error { e },
        },
    }
}

pub const UNREAD: &str = "the box answered in a shape this page does not read";

/// # Errors
/// The box refused it, or answered in another shape.
pub(crate) fn answered<T: FromJson>(a: Answer) -> Result<T, String> {
    match a {
        Answer::Done { body } => {
            prodrome_json::from_slice(body.bytes()).map_err(|e| format!("{UNREAD} ({e})"))
        }
        Answer::Refused { words, .. } => Err(words),
    }
}

/// `s` as `encodeURIComponent` spells it.
#[must_use]
pub(crate) fn component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(char::from(b));
        } else {
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            out.push('%');
            out.push(char::from(HEX[usize::from(b >> 4)]));
            out.push(char::from(HEX[usize::from(b & 0xf)]));
        }
    }
    out
}

/// `?name=value&…` of the non-empty fields, each value encoded; `""` for none.
#[must_use]
pub(crate) fn search(fields: &[(&str, &str)]) -> String {
    let pairs: Vec<String> = fields
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(n, v)| format!("{n}={}", component(v)))
        .collect();
    if pairs.is_empty() {
        String::new()
    } else {
        format!("?{}", pairs.join("&"))
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Held<T> {
    pub(crate) reading: Reading<T>,
    pub(crate) behind: Option<Behind>,
}

impl<T> Held<T> {
    #[must_use]
    pub(crate) const fn loading() -> Self {
        Held {
            reading: Reading::Loading,
            behind: None,
        }
    }
}

impl<T: FromJson> Held<T> {
    #[must_use]
    pub(crate) fn of(reading: Reading<Answer>, behind: Option<Behind>) -> Self {
        Held {
            reading: read(reading),
            behind,
        }
    }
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
