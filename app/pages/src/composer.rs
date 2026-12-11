//! The composer. Its question (words, chips and files) is the tab's draft for the conversation
//! (`Local::Draft`); the box empties when the draft leaves.

use crate::part::Mark;
use crate::question::Question;
use prodrome_json::FromJson;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

use suzatary_api::wire::Uploaded;
use suzatary_base::opaque::Opaque;
use suzatary_base::reference::Reference;
use suzatary_held::attachment::{Attachment, AttachmentId};
use suzatary_topics::wire::topics::{AttachmentRow, TurnRow};
use ts_rs::TS;
use viewtree::Attr::{
    Accept, AriaLabel, Class, Data, Disabled, Hidden, Multiple, Placeholder, Rows, Title, Type,
    Value,
};
use viewtree::{Key, Node, Picked, view};

use crate::chats::readonly;
use crate::chrome::mark;
use crate::places::Place;
use crate::runtime::{AppEffect, Keys, Local, Reach, Register};
use prosopon::{answered, read};
use viewtree::Answer;

/// The most files one turn holds, as the box takes it.
const MAX_FILES: usize = suzatary_lines::secretary::lines_rule::MAX_ATTACHMENTS_PER_TURN;

/// A file the device holds for the box (`Local::Uploads`): `preview` draws it before the box has it.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
#[ts(rename = "OnDevice")]
pub(crate) struct OnDevice {
    #[ts(type = "string")]
    id: AttachmentId,
    /// An address the browser draws the bytes from.
    preview: String,
    standing: Holding,
}

/// Where a file the device holds stands with the box.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
#[serde(tag = "type")]
pub(crate) enum Holding {
    /// Not put yet: the exchange puts it before the line naming it.
    Owed,
    /// The box would not keep it: it names an identity number. The owner's Drive or nowhere, on their say.
    Withheld { why: String, folder: String },
}

/// `Local::Uploads`.
#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "UploadsRead")]
pub struct Uploads {
    pub(crate) files: Vec<OnDevice>,
}

/// What a Send asks: a question, or the question the person chose to edit, asked again.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mode {
    Asking,
    Editing { question: String },
}

/// `Local::Draft`: the box's question, and the other questions a conflict sets beside it.
#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "DraftRead")]
pub struct Read {
    pub(crate) draft: Question,
    pub(crate) others: Vec<Question>,
}

/// How a write of the draft rests: on what the box last saw, or on every side of a conflict.
#[derive(Debug, Clone, Copy, Serialize)]
enum How {
    Typed,
    Settled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sent {
    pub(crate) text: String,
    pub(crate) references: Vec<String>,
    /// Kept on the box.
    pub(crate) files: Vec<AttachmentRow>,
    /// Each file the box answered an upload with, in `files`' order: what a tab seals into its turn.
    pub(crate) attachments: Vec<serde_json::Value>,
    pub(crate) mode: Mode,
}

/// The box asked to keep a file private in the owner's Drive.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Asking(pub AttachmentId);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ev {
    Typed(String),
    Picked(Vec<Picked>),
    Detached(String),
    Unfiled(String),
    KeepPrivate(String),
    Drop(String),
    KeepMine,
    Take(Question),
    Cancel,
    Send,
    /// Stops the running round when nothing is being edited.
    Stop,
    Up,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Then {
    Send(Sent),
    Stop,
    Up,
}

pub(crate) fn effects<A>(
    outs: Vec<Out>,
    ask: fn(Asking) -> A,
) -> (Vec<crate::runtime::Effect<A>>, Vec<Then>) {
    use crate::runtime::Effect;
    let mut effects = Vec::new();
    let mut then = Vec::new();
    for o in outs {
        match o {
            Out::Keep(register, value) => {
                effects.push(Effect::Other(AppEffect::Keep { register, value }));
            }
            Out::Hold { id, base64 } => effects.push(Effect::Other(AppEffect::Hold { id, base64 })),
            Out::LetGo(id) => effects.push(Effect::Other(AppEffect::LetGo { id })),
            Out::Put { asking, name } => effects.push(Effect::Other(AppEffect::Put {
                id: asking.0.clone(),
                ask: ask(asking),
                name,
            })),
            Out::Focus => effects.push(Effect::Focus {
                field: "compose".to_owned(),
            }),
            Out::Toast(words) => effects.push(Effect::Toast { words }),
            Out::Send(sent) => then.push(Then::Send(sent)),
            Out::Stop => then.push(Then::Stop),
            Out::Up => then.push(Then::Up),
        }
    }
    (effects, then)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Out {
    Keep(Register, serde_json::Value),
    /// The file's bytes kept on the device until the box has them.
    Hold {
        id: AttachmentId,
        base64: String,
    },
    /// The device lets go of a file nothing will name.
    LetGo(AttachmentId),
    /// The file kept private in the owner's Drive, under `name`.
    Put {
        asking: Asking,
        name: String,
    },
    Focus,
    Send(Sent),
    Stop,
    Up,
    Toast(String),
}

#[derive(Debug, Clone)]
pub(crate) struct Composer {
    draft: String,
    text: String,
    references: Vec<String>,
    files: Vec<AttachmentRow>,
    /// Each file as a turn holds it, by its id ([`Sent::attachments`]), built on the device from its bytes.
    kept: BTreeMap<String, serde_json::Value>,
    mode: Mode,
    /// The files the device holds for the box, as it last read them.
    device: Vec<OnDevice>,
    /// The withheld files the owner asked the box to keep private, until it answers.
    keeping: BTreeSet<String>,
    others: Vec<Question>,
    /// A question sent and not sealed yet: its words stay in the box until the tab has kept its
    /// line, so a page closed in between loses nothing ([`Composer::sealed`]).
    sealing: Option<String>,
    drafted: Drafted,
}

/// Whether the draft the device keeps has been read into the box: until it is, an empty box is no
/// empty composer, since the draft lands over whatever is put there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drafted {
    Unread,
    Read,
}

fn register(draft: &str) -> Register {
    Register::Draft {
        id: draft.to_owned(),
    }
}

impl Composer {
    #[must_use]
    pub(crate) fn of(draft: &str, seeded: &[String]) -> Composer {
        let mut references: Vec<String> = Vec::new();
        for r in seeded {
            // A todo named by its genesis is no thing the secretary reads: it reads a chain's.
            let seeds = r
                .parse::<Reference>()
                .is_ok_and(|r| !matches!(r, Reference::Global(_)));
            if seeds && !references.contains(r) {
                references.push(r.clone());
            }
        }
        Composer {
            draft: draft.to_owned(),
            text: String::new(),
            references,
            files: Vec::new(),
            kept: BTreeMap::new(),
            mode: Mode::Asking,
            device: Vec::new(),
            keeping: BTreeSet::new(),
            others: Vec::new(),
            sealing: None,
            drafted: Drafted::Unread,
        }
    }

    /// The tab's draft this composer's words are kept in.
    #[must_use]
    pub(crate) fn watching(&self) -> Local {
        Local::Draft {
            id: self.draft.clone(),
        }
    }

    /// The device's files, as it last read them.
    pub(crate) fn on_device(&mut self, r: viewtree::kit::Reading<Answer>) {
        if let viewtree::kit::Reading::Val { v } = read::<Uploads>(r) {
            self.device = v.files;
        }
    }

    /// Each file in the box that the box would not keep, with why and the folder it may be kept in.
    fn withheld(&self) -> Vec<(&AttachmentRow, &str, &str)> {
        self.files
            .iter()
            .filter_map(|f| {
                self.device.iter().find_map(|d| match &d.standing {
                    Holding::Withheld { why, folder } if d.id.as_str() == f.id => {
                        Some((f, why.as_str(), folder.as_str()))
                    }
                    Holding::Withheld { .. } | Holding::Owed => None,
                })
            })
            .collect()
    }

    #[must_use]
    pub(crate) fn empty(&self) -> bool {
        self.text.is_empty() && self.files.is_empty()
    }

    /// Whether words handed back would land in an empty box: its draft read, and nothing typed,
    /// attached or on its way, so they overwrite nothing the person did since.
    #[must_use]
    pub(crate) fn takes_back(&self) -> bool {
        self.drafted == Drafted::Read
            && self.empty()
            && self.references.is_empty()
            && self.sealing.is_none()
    }

    /// A refused question placed in the box where it takes words back ([`Composer::takes_back`]),
    /// as it was sent; none where it does not. Nothing in flight (`sealing`) is touched.
    pub(crate) fn place(&mut self, sent: &Sent) -> Option<Vec<Out>> {
        if !self.takes_back() {
            return None;
        }
        Some(self.tracked(|c| {
            c.references.clone_from(&sent.references);
            c.files.clone_from(&sent.files);
            c.kept = by_id(&sent.attachments);
            c.mode = sent.mode.clone();
            c.text.clone_from(&sent.text);
            Vec::new()
        }))
    }

    #[must_use]
    pub(crate) fn editing(&self) -> bool {
        matches!(self.mode, Mode::Editing { .. })
    }

    /// The question as a draft keeps it: a file is in it only where this composer holds the file as a turn does, and
    /// a file kept private is not, since its attachment carries the file's text, which the register is no place for.
    fn question(&self) -> Question {
        let (files, attachments) = self
            .files
            .iter()
            .filter(|f| f.private.is_empty())
            .filter_map(|f| Some((f.clone(), Opaque(self.kept.get(&f.id)?.clone()))))
            .unzip();
        Question {
            text: self.text.clone(),
            references: self.references.clone(),
            files,
            attachments,
        }
    }

    /// A stored question as the composer's own.
    fn adopt(&mut self, q: Question) {
        self.text = q.text;
        self.references = q.references;
        self.files = q.files;
        self.kept = by_id(q.attachments.iter().map(|a| &a.0));
    }

    /// What `change` does, then one write of the question if it moved: every way the question changes is written.
    fn tracked(&mut self, change: impl FnOnce(&mut Self) -> Vec<Out>) -> Vec<Out> {
        let before = self.question();
        let mut out = change(self);
        if self.question() != before && !out.iter().any(|o| matches!(o, Out::Keep(..))) {
            out.push(self.keep(How::Typed));
        }
        out
    }

    fn keep(&self, how: How) -> Out {
        Out::Keep(
            register(&self.draft),
            serde_json::json!({ "type": how, "draft": self.question() }),
        )
    }

    pub(crate) fn held(&mut self, r: viewtree::kit::Reading<Answer>) {
        match read::<Read>(r) {
            viewtree::kit::Reading::Val { v } => {
                if v.draft != self.question() {
                    // The chips a page seeded stand beside the draft's when it is first read.
                    let seeded = match self.drafted {
                        Drafted::Unread => std::mem::take(&mut self.references),
                        Drafted::Read => Vec::new(),
                    };
                    self.adopt(v.draft);
                    for r in seeded {
                        if !self.references.contains(&r) {
                            self.references.push(r);
                        }
                    }
                }
                self.others = v.others;
                self.drafted = Drafted::Read;
            }
            viewtree::kit::Reading::Error { .. } => self.drafted = Drafted::Read,
            viewtree::kit::Reading::Loading => {}
        }
    }

    /// Attaching the same reference twice is one chip.
    pub(crate) fn attach(&mut self, reference: String) -> Vec<Out> {
        self.tracked(|c| {
            if !c.references.contains(&reference) {
                c.references.push(reference);
            }
            vec![focus()]
        })
    }

    /// A quote, not a reference, since a turn is no place.
    pub(crate) fn quote(&mut self, said: &str) -> Vec<Out> {
        let cut: String = if said.chars().count() > 200 {
            format!(
                "{}…",
                suzatary_base::spelling::shorten(said, 200).to_owned()
            )
        } else {
            said.to_owned()
        };
        let lead = if self.text.is_empty() {
            String::new()
        } else {
            format!("{}\n\n", self.text)
        };
        self.tracked(|c| {
            c.text = format!("{lead}> {}\n\n", cut.replace('\n', "\n> "));
            vec![focus()]
        })
    }

    /// `question`, the turn of the line named `line`, in the box to be edited.
    pub(crate) fn edit(&mut self, question: &TurnRow, line: String) -> Vec<Out> {
        let suzatary_topics::wire::topics::Speaker::Person {
            references,
            attachments,
            ..
        } = &question.who
        else {
            return Vec::new();
        };
        self.tracked(|c| {
            c.mode = Mode::Editing { question: line };
            c.references = references.iter().map(ToString::to_string).collect();
            c.files.clone_from(attachments);
            c.text.clone_from(&question.text);
            vec![focus()]
        })
    }

    /// The question sent is the device's: the box empties, or, where the person typed past it
    /// meanwhile, keeps what they typed and lets the chips and files go with the question.
    pub(crate) fn sealed(&mut self) -> Vec<Out> {
        self.tracked(|c| match c.sealing.take() {
            Some(sent) if c.text.trim() == sent => c.emptied(),
            Some(_) => {
                c.clear_question();
                vec![c.keep(How::Settled)]
            }
            None => Vec::new(),
        })
    }

    pub(crate) fn failed(&mut self, sent: Sent) -> Vec<Out> {
        self.sealing = None;
        if !self.empty() || !self.references.is_empty() {
            return Vec::new();
        }
        self.tracked(|c| {
            c.references = sent.references;
            c.kept = by_id(&sent.attachments);
            c.files = sent.files;
            c.mode = sent.mode;
            c.text = sent.text;
            Vec::new()
        })
    }

    pub(crate) fn update(&mut self, ev: Ev) -> Vec<Out> {
        self.tracked(|c| c.step(ev))
    }

    fn step(&mut self, ev: Ev) -> Vec<Out> {
        match ev {
            Ev::Typed(text) => {
                self.text = text;
                Vec::new()
            }
            Ev::Picked(files) => {
                // The box refuses a turn past `MAX_FILES`, so no more are taken here.
                let room = MAX_FILES.saturating_sub(self.files.len());
                let over = files.len() > room;
                let mut out: Vec<Out> = files
                    .into_iter()
                    .take(room)
                    .flat_map(|f| self.pick(f))
                    .collect();
                if over {
                    out.push(Out::Toast(format!(
                        "At most {MAX_FILES} files in one turn."
                    )));
                }
                out
            }
            Ev::Detached(r) => {
                self.references.retain(|x| *x != r);
                Vec::new()
            }
            Ev::Unfiled(id) | Ev::Drop(id) => self.unfile(&id),
            Ev::KeepPrivate(id) => {
                let name = self
                    .withheld()
                    .into_iter()
                    .find(|(f, ..)| f.id == id)
                    .map(|(f, ..)| f.name.clone());
                match (name, id.parse::<AttachmentId>()) {
                    (Some(name), Ok(hash)) if self.keeping.insert(id.clone()) => {
                        vec![Out::Put {
                            asking: Asking(hash),
                            name,
                        }]
                    }
                    _ => Vec::new(),
                }
            }
            Ev::KeepMine => {
                self.others.clear();
                vec![self.keep(How::Settled)]
            }
            Ev::Take(question) => {
                self.others.clear();
                self.adopt(question);
                vec![self.keep(How::Settled)]
            }
            Ev::Cancel => self.cancelled(),
            Ev::Send => self.send(),
            Ev::Stop if self.editing() => self.cancelled(),
            Ev::Stop => vec![Out::Stop],
            Ev::Up => vec![Out::Up],
        }
    }

    /// A file picked: built into the attachment a turn holds, kept on the device, and shown at once. The device
    /// puts its bytes before it hands over the line naming it, so nothing waits on the box.
    fn pick(&mut self, f: Picked) -> Vec<Out> {
        match attached(&f) {
            Err(why) => vec![Out::Toast(why)],
            Ok((hash, row, attachment)) => {
                if self.files.iter().any(|x| x.id == row.id) {
                    return Vec::new();
                }
                self.kept.insert(row.id.clone(), attachment);
                self.files.push(row);
                vec![Out::Hold {
                    id: hash,
                    base64: f.base64,
                }]
            }
        }
    }

    /// A file taken off the question; the device lets go of its bytes where this box picked it. A file of a
    /// question being edited was kept by its own line, which may still need the bytes.
    fn unfile(&mut self, id: &str) -> Vec<Out> {
        self.files.retain(|f| f.id != id);
        self.keeping.remove(id);
        self.released(id)
    }

    fn released(&mut self, id: &str) -> Vec<Out> {
        match (self.kept.remove(id), id.parse::<AttachmentId>()) {
            (Some(_), Ok(hash)) => vec![Out::LetGo(hash)],
            (Some(_), Err(_)) | (None, _) => Vec::new(),
        }
    }

    /// The question given up: the files picked for it go with it, and the device lets go of their bytes.
    fn cancelled(&mut self) -> Vec<Out> {
        let picked: Vec<String> = self.kept.keys().cloned().collect();
        let mut out: Vec<Out> = picked.iter().flat_map(|id| self.released(id)).collect();
        out.extend(self.emptied());
        out
    }

    /// The chips go with the question, not the box, and so do its files.
    fn emptied(&mut self) -> Vec<Out> {
        self.clear_question();
        self.text.clear();
        Vec::new()
    }

    fn clear_question(&mut self) {
        self.references.clear();
        self.files.clear();
        self.kept.clear();
        self.keeping.clear();
        self.mode = Mode::Asking;
    }

    fn send(&mut self) -> Vec<Out> {
        if self.text.trim().is_empty() && self.files.is_empty() || self.sealing.is_some() {
            return Vec::new();
        }
        if !self.withheld().is_empty() {
            return vec![Out::Toast("Answer the file above first.".to_owned())];
        }
        let sent = Sent {
            text: self.text.trim().to_owned(),
            references: self.references.clone(),
            files: self.files.clone(),
            attachments: self
                .files
                .iter()
                .filter_map(|f| self.kept.get(&f.id).cloned())
                .collect(),
            mode: self.mode.clone(),
        };
        // A question and an edit are sealed in the tab: the words stay until the line is kept.
        self.sealing = Some(sent.text.clone());
        vec![Out::Send(sent)]
    }

    /// The box's answer to keeping `ask`'s file private: the file as the turn now holds it.
    pub(crate) fn answered(&mut self, ask: &Asking, a: Answer) -> Vec<Out> {
        self.tracked(|c| c.answer(ask, a))
    }

    fn answer(&mut self, ask: &Asking, a: Answer) -> Vec<Out> {
        let id = ask.0.to_string();
        // A file dropped meanwhile is no longer asked for.
        if !self.keeping.remove(&id) {
            return Vec::new();
        }
        match answered::<Uploaded>(a) {
            Ok(Uploaded::Kept { file, attachment }) => {
                if let (Some(at), Ok(attachment)) = (
                    self.files.iter().position(|f| f.id == id),
                    serde_json::to_value(&attachment),
                ) {
                    self.files[at] = file;
                    self.kept.insert(id, attachment);
                }
                Vec::new()
            }
            // The box keeps a file private only where asked, and withholds nothing it is asked to keep.
            Ok(Uploaded::Sensitive { why, .. }) => vec![Out::Toast(why)],
            Err(e) => vec![Out::Toast(e)],
        }
    }
}

const fn focus() -> Out {
    Out::Focus
}

/// Each attachment by the hash it names.
fn by_id<'a>(
    attachments: impl IntoIterator<Item = &'a serde_json::Value>,
) -> BTreeMap<String, serde_json::Value> {
    attachments
        .into_iter()
        .filter_map(|a| Some((a.get("id")?.as_str()?.to_owned(), a.clone())))
        .collect()
}

/// A pick as the box would keep it, built from its bytes: its hash, its row and the attachment a turn holds.
fn attached(f: &Picked) -> Result<(AttachmentId, AttachmentRow, serde_json::Value), String> {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(f.base64.trim())
        .map_err(|_| "That file could not be read.".to_owned())?;
    let attachment = Attachment::accept(&bytes)
        .and_then(|a| a.named(&f.name))
        .map_err(|e| e.to_string())?;
    let value = serde_json::to_value(&attachment).map_err(|e| e.to_string())?;
    Ok((
        attachment.id.clone(),
        AttachmentRow::from(&attachment),
        value,
    ))
}

/// A photo as itself, a PDF by its name, a private file by its name and where it is kept.
#[must_use]
pub(crate) fn attachment<M>(f: &AttachmentRow) -> Node<M> {
    previewed(f, None)
}

/// [`attachment`], a photo drawn from `preview` where the device holds its bytes and the box does not yet.
fn previewed<M>(f: &AttachmentRow, preview: Option<&str>) -> Node<M> {
    let chip = |icon: Mark, name: &str, title: String| {
        view! { Span "filechip" {Title => title} [mark(icon), view! { Span "filename" [name] }] }
    };
    if !f.private.is_empty() {
        let name = if f.name.is_empty() {
            "private file"
        } else {
            &f.name
        };
        chip(
            Mark::Lock,
            name,
            format!("Kept private in your Drive at {}", f.private),
        )
    } else if f.media_type == "application/pdf" {
        let name = if f.name.is_empty() { "PDF" } else { &f.name };
        chip(Mark::Doc, name, name.to_owned())
    } else {
        let src = preview.map_or_else(|| Place::Attachment(&f.id).href(), str::to_owned);
        view! { Img "turnphoto" {viewtree::Attr::Src => src, viewtree::Attr::Alt => "photo", viewtree::Attr::Loading => "lazy"} }
    }
}

/// Ctrl/⌘-Enter sends on every device, a bare Enter where there is a keyboard too; Escape stops;
/// ↑ in an empty box edits.
#[derive(Debug, Clone, Copy)]
struct Pressing {
    keys: Keys,
    empty: bool,
}

fn key(
    k: Pressing,
    Key {
        name,
        ctrl,
        meta,
        shift,
        ..
    }: Key,
) -> Option<Ev> {
    match name.as_str() {
        "Escape" => Some(Ev::Stop),
        "ArrowUp" if k.empty && !ctrl && !meta && !shift => Some(Ev::Up),
        "Enter" if ctrl || meta => Some(Ev::Send),
        "Enter" if k.keys == Keys::Physical && !shift => Some(Ev::Send),
        _ => None,
    }
}

pub(crate) fn view(c: &Composer, reach: &Reach, keys: Keys) -> Node<Ev> {
    match reach {
        Reach::Writes => {}
        Reach::Waits => return view! { Div "compose" },
        Reach::Reads { .. } => return view! { Div "compose" [readonly(reach)] },
    }
    let quiet = c.text.trim().is_empty() && c.files.is_empty();
    let held: Vec<Node<Ev>> = c
        .withheld()
        .into_iter()
        .map(|(f, why, folder)| {
            let name = if f.name.is_empty() { "This photo" } else { f.name.as_str() };
            view! { Div "composeheld" [
                view! { P [format!("{name}: {why}.")] },
                view! { P [format!("Keep it in your Drive at {folder}? The secretary reads its text with those numbers blacked out, and reading it again or sending it asks you first.")] },
                view! { Div "composeheldacts" [
                    view! { Button "composeheldkeep" {Type => "button", Disabled => c.keeping.contains(&f.id)} @click(Ev::KeepPrivate(f.id.clone())) ["Keep it private"] },
                    view! { Button "composeheldrop" {Type => "button"} @click(Ev::Drop(f.id.clone())) ["Don't send it"] },
                ] },
            ] }
        })
        .collect();
    let withheld = c.withheld();
    let thumbs: Vec<Node<Ev>> = c
        .files
        .iter()
        .filter(|f| !withheld.iter().any(|(w, ..)| w.id == f.id))
        .map(|f| {
            let preview = c.device.iter().find(|d| d.id.as_str() == f.id).map(|d| d.preview.as_str());
            view! { Span "composethumb" [previewed(f, preview), view! { Button "chipdrop" {Type => "button", Title => "Remove"} @click(Ev::Unfiled(f.id.clone())) ["×"] }] }
        })
        .collect();
    let chips: Vec<Node<Ev>> = c
        .references
        .iter()
        .map(|r| {
            let kind = r.split(':').next().unwrap_or("");
            view! { Span {Class => format!("composechip ref-{kind}")} [r.as_str(), view! { Button "chipdrop" {Type => "button", Title => "Remove"} @click(Ev::Detached(r.clone())) ["×"] }] }
        })
        .collect();
    let elsewhere = (!c.others.is_empty()).then(|| {
        view! { Div "composeelsewhere" [
            view! { P "legend" ["This draft was also typed elsewhere. Keep what is in the box, or take the other words:"] },
            view! { Button "composekeep" {Type => "button"} @click(Ev::KeepMine) ["Keep mine"] },
            c.others.iter().map(|o| view! { Button "composeuse" {Type => "button"} @click(Ev::Take(o.clone())) [if o.text.is_empty() { "(nothing)" } else { o.text.as_str() }] }).collect::<Vec<_>>(),
        ] }
    });
    let pressing = Pressing {
        keys,
        empty: c.empty(),
    };
    let textbox = viewtree::node::el(viewtree::Tag::Textarea)
        .set(Class, "composebox")
        .set(Rows, "1")
        .set(Placeholder, "Ask, or say what to do")
        .set(Value, &c.text)
        .set(Data("field"), "compose")
        .input(Ev::Typed)
        .keydown_of(pressing, key)
        .node();
    view! { Div "compose" [
        view! { Div "composeediting" {Hidden => !c.editing()} [
            view! { Span ["Editing your question — Send asks it again"] },
            view! { Button "composecancel" {Type => "button"} @click(Ev::Cancel) ["Cancel"] },
        ] },
        elsewhere,
        view! { Div "composechips" [chips] },
        view! { Div "composethumbs" [held, thumbs] },
        view! { Div {Class => if quiet { "composefield unsaid" } else { "composefield" }} [
            view! { Label "composeattach" {Title => "Attach a photo or PDF", AriaLabel => "Attach a photo or PDF"} [
                mark(Mark::Clip),
                view! { Input {Type => "file", Accept => "image/*,application/pdf", Multiple => true, Hidden => true} @files(Ev::Picked) },
            ] },
            textbox,
            view! { Button "composesend" {Type => "button", Title => "Send", AriaLabel => "Send"} @click(Ev::Send) [mark(Mark::Send)] },
        ] },
    ] }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The composer is seeded with the references the secretary reads, never a todo named by
    /// its genesis, nor a string that is no reference.
    #[test]
    fn a_seed_by_genesis_is_not_taken() {
        let seeds = [
            "todo:life/x".to_owned(),
            "todo:+3f2a9c1b2d4e/x".to_owned(),
            "not a reference".to_owned(),
        ];
        let composer = Composer::of("d", &seeds);
        assert_eq!(composer.references, vec!["todo:life/x".to_owned()]);
    }

    /// Typing after a send is the next draft; a failed send comes back only into an empty box.
    #[test]
    fn a_failed_send_comes_back_only_into_an_empty_box() {
        let mut c = Composer::of("c", &[]);
        c.update(Ev::Typed("first".to_owned()));
        let sent = c
            .update(Ev::Send)
            .into_iter()
            .find_map(|o| if let Out::Send(s) = o { Some(s) } else { None });
        let sent = sent.expect("a written box sends");
        c.sealed();
        assert!(c.empty());
        c.update(Ev::Typed("next".to_owned()));
        c.failed(sent.clone());
        assert_eq!(
            c.text, "next",
            "a failure never overwrites what was typed since"
        );
        c.update(Ev::Typed(String::new()));
        c.failed(sent);
        assert_eq!(c.text, "first", "into an empty box it comes back");
    }

    /// A question's words stay in the box until the tab has kept its line, so a page closed just
    /// after Send loses nothing; a second Send meanwhile sends nothing, and what is typed past the
    /// question meanwhile stays when it is kept.
    #[test]
    fn a_question_stays_in_the_box_until_it_is_kept() {
        let sends = |outs: Vec<Out>| outs.iter().filter(|o| matches!(o, Out::Send(_))).count();
        let mut c = Composer::of("c", &[]);
        c.update(Ev::Typed("first".to_owned()));
        assert_eq!(sends(c.update(Ev::Send)), 1);
        assert_eq!(c.text, "first", "not kept yet");
        assert_eq!(sends(c.update(Ev::Send)), 0, "one question, sent once");
        c.sealed();
        assert!(c.empty(), "kept, the box empties");

        c.update(Ev::Typed("second".to_owned()));
        assert_eq!(sends(c.update(Ev::Send)), 1);
        c.update(Ev::Typed("second, and a third".to_owned()));
        c.sealed();
        assert_eq!(c.text, "second, and a third", "what was typed since stays");
    }
}
