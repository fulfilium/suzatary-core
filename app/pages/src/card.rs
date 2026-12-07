//! A proposal card, drawn the same in a conversation, the Inbox and Settings. Its text is set as
//! text, a yes is confirmed by a second press, and a tap carries an index, never a body.

use crate::part::Tag;
use std::collections::BTreeMap;

use prodrome_json::FromJson;
use serde::Serialize;
use suzatary_base::opaque;
use suzatary_base::reference::Reference;
use suzatary_inbox::wire::inbox::{
    Asker, Asks, CardAnswer, CardFile, CardLink, CodingFile, CodingSession, FileFrom, FixThen,
    ProposedAct, ProposedObject, Reaches, Subject,
};
use suzatary_topics::wire::topics::{ProposalRow, ProposalState, TapDrawn};
use viewtree::Attr::{
    Autocapitalize, Autocomplete, Autocorrect, Class, Data, Hidden, Href, Open, Pattern,
    Placeholder, Required, Spellcheck, Title, Type,
};
use viewtree::kit::para;
use viewtree::node::slot;
use viewtree::{Node, view};

use crate::chrome::{Chips, link, prose};
use crate::digest;
use crate::intents::{Intents, Shown};
use crate::named::Names;
use crate::places::Place;
use crate::runtime::{
    Act, Answering, AppEffect, Asked, Local, Outcome, Reach, Register, Said, Secret, Untrusted,
};
use crate::settings::Section;
use crate::zone::{Offset, when};
use prosopon::answered;
use viewtree::Answer;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key {
    pub conversation: String,
    pub index: u32,
}

impl Key {
    #[must_use]
    pub(crate) fn of(conversation: &str, row: &ProposalRow) -> Key {
        Key {
            conversation: conversation.to_owned(),
            index: u32::try_from(row.index).unwrap_or(u32::MAX),
        }
    }

    #[must_use]
    pub(crate) fn print(&self) -> String {
        format!("{}/{}", self.conversation, self.index)
    }

    /// `proposal:<conversation>/<index>`.
    #[must_use]
    pub(crate) fn reference(&self) -> String {
        format!("proposal:{}", self.print())
    }

    fn register(&self) -> Local {
        Local::Ui {
            key: format!("card/{}", self.print()),
        }
    }

    fn kept(&self) -> Register {
        Register::Ui {
            key: format!("card/{}", self.print()),
        }
    }

    fn field(&self, what: &str) -> String {
        format!("{what}/{}", self.print())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, FromJson)]
#[serde(tag = "type")]
pub enum Step {
    #[default]
    Idle,
    Confirming {
        verb: String,
    },
    Saying {
        /// `dismiss` or `drop`.
        verb: String,
    },
}

/// A card's state on this device; a value's words are its field's alone, in the DOM.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, FromJson)]
pub(crate) struct Ui {
    step: Step,
    text: String,
    details: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ev {
    Open(Step),
    Typed(String),
    Close,
    Details(bool),
    Yes(usize),
    Dismiss,
    Acknowledge,
    Drop,
    Reply,
    Fix,
}

/// A link's card follows a yes by sending the link again.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Then {
    pub after: After,
    pub yes: bool,
}

/// What the page does once the box took a tap.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum After {
    /// Says what was done.
    Toast { done: String },
    /// Goes to the place of the app a fix continues on.
    Go { href: String },
    /// Leaves the app for the path the box serves a fix's next step on.
    Leave { href: String },
}

impl After {
    fn toast(done: impl Into<String>) -> Self {
        After::Toast { done: done.into() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Out {
    Keep(Register, serde_json::Value),
    Act(Key, Act, Secret, Then),
    /// Sign the registration of a key, then tap the card.
    Endorse(Key, String, String, Then, String, Asked),
    Reply(Key),
    Focus(String),
    Toast(String),
    Go(String),
    Leave(String),
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Cards {
    uis: BTreeMap<Key, Ui>,
    /// Taps whose answer was lost, by the card's signature when tapped.
    lost: BTreeMap<Key, String>,
}

/// Whether the tab seals the answer as an object (`web/src/stores/asks.ts`'s `taking`): a tap that carries no value and no
/// endorsement, a dismissal and a drop.
fn sealed(answer: &Answering, secret: &Secret) -> bool {
    match answer {
        Answering::Tap { endorsement, .. } => {
            endorsement.is_none() && matches!(secret, Secret::None)
        }
        Answering::Dismiss { .. } | Answering::Acknowledge | Answering::Drop { .. } => true,
        Answering::Fix => false,
    }
}

/// The card as its row showed it.
fn asked(key: &Key, row: &ProposalRow) -> Asked {
    Asked {
        conversation: key.conversation.clone(),
        index: key.index,
        proposal: row.proposal.clone(),
        from: signature(row),
    }
}

/// What moves when the box records an answer to a proposal (`asks.signature`).
#[must_use]
pub(crate) fn signature(p: &ProposalRow) -> String {
    format!(
        "{}:{}:{}",
        word(&p.state),
        p.tries,
        p.coding.as_ref().map_or("", coding_state)
    )
}

fn word<T: Serialize>(t: &T) -> String {
    match serde_json::to_value(t) {
        Ok(serde_json::Value::String(s)) => s,
        Ok(_) | Err(_) => String::new(),
    }
}

fn tag_of<T: Serialize>(t: &T, field: &str) -> String {
    serde_json::to_value(t)
        .ok()
        .and_then(|v| v.get(field).and_then(|k| k.as_str().map(str::to_owned)))
        .unwrap_or_default()
}

fn coding_state(c: &CodingSession) -> &'static str {
    match c {
        CodingSession::Fired { .. } => "fired",
        CodingSession::Reported { .. } => "reported",
        CodingSession::Merged { .. } => "merged",
        CodingSession::Dropped { .. } => "dropped",
    }
}

#[must_use]
pub const fn answerable(s: ProposalState) -> bool {
    matches!(
        s,
        ProposalState::Standing
            | ProposalState::Failed
            | ProposalState::Refused
            | ProposalState::Unfinished
    )
}

fn tried(n: u32) -> String {
    match n {
        0 => String::new(),
        1 => "tried once".to_owned(),
        n => format!("tried {n} times"),
    }
}

#[must_use]
pub(crate) fn said(p: &ProposalRow) -> String {
    let again = if p.tries > 1 {
        format!(" ({})", tried(p.tries))
    } else {
        String::new()
    };
    let o = &p.outcome;
    match p.state {
        ProposalState::Standing => String::new(),
        ProposalState::Sent => format!("Sent to {o}{again}"),
        ProposalState::Applied => format!("Applied: {o}{again}"),
        ProposalState::Started => format!("Running: {o}"),
        ProposalState::Acted => format!("Done: {o}{again}"),
        ProposalState::Failed => format!("{}, {}: {o}", p.card.failed, tried(p.tries)),
        ProposalState::Refused => format!(
            "{}, {}: {o}. Trying again would be refused the same way.",
            p.card.failed,
            tried(p.tries)
        ),
        ProposalState::Unfinished => format!("Unfinished, {}: {o}", tried(p.tries)),
        ProposalState::Unknown => {
            format!("Failed, {}: {o}. {}", tried(p.tries), p.card.uncertain)
        }
        ProposalState::Checked => format!(
            "Failed, {}: {o}. You checked it; it is never tried again.",
            tried(p.tries)
        ),
        ProposalState::Dismissed => format!("Dismissed: {o}"),
        // Housekeeping, never the owner's words: `outcome` is not read.
        ProposalState::Superseded => "Replaced by a later draft.".to_owned(),
        ProposalState::Withdrawn => format!("Withdrawn: {o}"),
        ProposalState::DoneElsewhere => format!("Done another way: {o}"),
        ProposalState::Unreadable => format!("Cannot be read: {o}"),
    }
}

fn asker_tag(a: &Asker) -> Option<(String, String)> {
    match a {
        Asker::Secretary {} => None,
        Asker::Triage {} => Some(("Triage".to_owned(), "The triage agent asks for this from mail anyone can send. Nothing changes until you answer.".to_owned())),
        Asker::Plugin { name } => Some((format!("{name} plugin"), format!("The {name} plugin asks for this. It only proposes; nothing happens until you answer."))),
        Asker::Setup {} => Some(("Setup".to_owned(), "The app asks for this itself, not the secretary: something it needs is not set up yet.".to_owned())),
        Asker::Box {} => Some(("App".to_owned(), "The app asks for this itself, not the secretary.".to_owned())),
    }
}

#[must_use]
pub(crate) fn asker_name(a: &Asker) -> String {
    match a {
        Asker::Secretary {} => "Secretary".to_owned(),
        Asker::Triage {} => "Triage".to_owned(),
        Asker::Plugin { name } => format!("{name} plugin"),
        Asker::Setup {} => "Setup".to_owned(),
        Asker::Box {} => "App".to_owned(),
    }
}

#[must_use]
pub(crate) const fn is_setup(a: &Asker) -> bool {
    match a {
        Asker::Setup {} => true,
        Asker::Secretary {} | Asker::Triage {} | Asker::Plugin { .. } | Asker::Box {} => false,
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Placed<'a> {
    Conversation,
    Inbox(&'a str),
    Setup,
    Settings,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Drawn<'a> {
    pub(crate) conversation: &'a str,
    pub(crate) row: &'a ProposalRow,
    pub(crate) placed: Placed<'a>,
    pub(crate) reach: &'a Reach,
    pub(crate) intents: &'a Intents,
    pub(crate) offsets: &'a [Offset],
    pub(crate) names: Names<'a>,
    pub(crate) opened: bool,
}

impl Cards {
    fn ui(&self, key: &Key) -> Ui {
        self.uis.get(key).cloned().unwrap_or_default()
    }

    /// A tap whose answer was lost is said once its row moves.
    pub(crate) fn settled<'a>(
        &mut self,
        row: impl Fn(&Key) -> Option<&'a ProposalRow>,
    ) -> Vec<Out> {
        let moved: Vec<(Key, String)> = self
            .lost
            .iter()
            .filter_map(|(k, was)| {
                row(k)
                    .filter(|r| signature(r) != *was)
                    .map(|r| (k.clone(), said(r)))
            })
            .collect();
        moved
            .into_iter()
            .map(|(k, words)| {
                self.lost.remove(&k);
                Out::Toast(words)
            })
            .collect()
    }

    pub(crate) fn held(&mut self, key: Key, v: &serde_json::Value) {
        self.uis
            .insert(key, opaque::typed::<Ui>(v).unwrap_or_default());
    }

    pub(crate) fn update(&mut self, key: &Key, row: &ProposalRow, ev: Ev) -> Vec<Out> {
        let was = self.ui(key);
        let rest = Ui {
            details: was.details,
            ..Ui::default()
        };
        let (ui, out) = match wants(key, row, &was, ev) {
            Wants::Ui(ui) => (ui, Vec::new()),
            Wants::Out(o) => (was.clone(), vec![o]),
            Wants::Answer(answer, after, secret) => {
                let yes = matches!(answer, Answering::Tap { .. });
                // A tap the tab seals is kept, not done: what it did is the card's own reading.
                let after = if sealed(&answer, &secret) {
                    After::toast("Tapped")
                } else {
                    after
                };
                let at = asked(key, row);
                let then = Then { after, yes };
                (
                    rest,
                    vec![Out::Act(
                        key.clone(),
                        Act::Answer { at, answer },
                        secret,
                        then,
                    )],
                )
            }
            Wants::Endorse(o) => (rest, vec![o]),
        };
        let mut out = out;
        if was.step != ui.step && matches!(ui.step, Step::Saying { .. }) {
            out.push(Out::Focus(key.field("reason")));
        }
        if ui != was {
            out.push(Out::Keep(
                key.kept(),
                serde_json::to_value(&ui).unwrap_or(serde_json::Value::Null),
            ));
        }
        self.uis.insert(key.clone(), ui);
        out
    }

    #[must_use]
    pub(crate) fn endorsed(key: &Key, at: Asked, note: String, then: Then, a: Answer) -> Vec<Out> {
        match answered::<crate::runtime::Endorsement>(a) {
            Ok(endorsement) => vec![Out::Act(
                key.clone(),
                Act::Answer {
                    at,
                    answer: Answering::Tap {
                        note,
                        always: false,
                        endorsement: Some(endorsement),
                    },
                },
                Secret::None,
                then,
            )],
            Err(e) => vec![Out::Toast(e)],
        }
    }

    pub(crate) fn answered(&mut self, key: &Key, signed: &str, then: &Then, a: Answer) -> Vec<Out> {
        match answered::<Outcome>(a) {
            Ok(Outcome::Answered {
                answer: Said::Taken,
                ..
            }) => vec![match &then.after {
                After::Toast { done } => Out::Toast(done.clone()),
                After::Go { href } => Out::Go(href.clone()),
                After::Leave { href } => Out::Leave(href.clone()),
            }],
            Ok(Outcome::Answered {
                answer: Said::Lost { .. },
                held: true,
            }) => {
                self.lost.insert(key.clone(), signed.to_owned());
                Vec::new()
            }
            Ok(
                Outcome::Already
                | Outcome::Answered {
                    answer: Said::Lost { .. } | Said::Refused { .. },
                    ..
                },
            ) => Vec::new(),
            Err(e) => vec![Out::Toast(e)],
        }
    }

    /// `within` stands inside it, after its own parts.
    #[must_use]
    pub(crate) fn view<M: 'static>(
        &self,
        d: Drawn<'_>,
        before: Option<Node<M>>,
        within: Vec<Node<M>>,
        lift: fn(Key, Ev) -> M,
    ) -> Node<M> {
        let key = Key::of(d.conversation, d.row);
        let (attrs, parts) = view(d, &self.ui(&key), &key);
        let mut el = viewtree::node::el(viewtree::Tag::Div);
        for (a, v) in attrs {
            el = el.set(a, v);
        }
        // Each part in its slot, so one coming or going never draws the value's field anew.
        let mapped: Vec<Node<M>> = parts
            .into_iter()
            .map(|n| {
                let k = key.clone();
                slot(n.map(|n| n.map(move |ev| lift(k.clone(), ev))))
            })
            .collect();
        el.child(slot(before)).child(mapped).child(within).node()
    }
}

enum Wants {
    Ui(Ui),
    Out(Out),
    Answer(Answering, After, Secret),
    Endorse(Out),
}

fn wants(key: &Key, row: &ProposalRow, ui: &Ui, ev: Ev) -> Wants {
    let performing: &[CardAnswer] = if row.card.problem.is_empty() {
        &row.card.answers
    } else {
        &[]
    };
    let note = || ui.text.trim().to_owned();
    let reason = |answer: fn(String) -> Answering, done: &str| {
        let r = note();
        if r.is_empty() {
            Wants::Out(Out::Focus(key.field("reason")))
        } else {
            Wants::Answer(answer(r), After::toast(done), Secret::None)
        }
    };
    match ev {
        Ev::Open(step) => Wants::Ui(Ui {
            details: ui.details || matches!(step, Step::Confirming { .. }),
            step,
            text: String::new(),
        }),
        Ev::Typed(text) => Wants::Ui(Ui { text, ..ui.clone() }),
        Ev::Close => Wants::Ui(Ui {
            details: ui.details,
            ..Ui::default()
        }),
        Ev::Details(details) => Wants::Ui(Ui {
            details,
            ..ui.clone()
        }),
        Ev::Yes(n) => match performing.get(n) {
            Some(a) => yes(key, row, a, ui),
            None => Wants::Ui(ui.clone()),
        },
        Ev::Dismiss => reason(|reason| Answering::Dismiss { reason }, "dismissed"),
        Ev::Drop => reason(|reason| Answering::Drop { reason }, "Dropped"),
        Ev::Acknowledge => Wants::Answer(
            Answering::Acknowledge,
            After::toast(row.card.check.clone()),
            Secret::None,
        ),
        Ev::Reply => Wants::Out(Out::Reply(key.clone())),
        Ev::Fix => match &row.card.link {
            Some(CardLink::Fix { then, .. }) => Wants::Answer(
                Answering::Fix,
                match then {
                    FixThen::Place { href } => After::Go { href: href.clone() },
                    FixThen::Leave { href } => After::Leave { href: href.clone() },
                },
                Secret::None,
            ),
            Some(CardLink::Page { .. }) | None => Wants::Ui(ui.clone()),
        },
    }
}

fn yes(key: &Key, row: &ProposalRow, a: &CardAnswer, ui: &Ui) -> Wants {
    let done = After::toast(a.done.clone());
    let note = ui.text.trim().to_owned();
    match &a.asks {
        Asks::Now => Wants::Answer(tap(String::new(), false), done, Secret::None),
        Asks::Value { .. } => Wants::Answer(
            tap(String::new(), false),
            done,
            Secret::Field {
                field: key.field("secret"),
                keep: key.print(),
            },
        ),
        Asks::Confirm { .. } => Wants::Answer(tap(note, false), done, Secret::None),
        Asks::Always { .. } => Wants::Answer(tap(note, true), done, Secret::None),
        Asks::Endorse { .. } => match &row.act {
            ProposedAct::Device { actor, key: device, .. } => Wants::Endorse(Out::Endorse(
                key.clone(),
                actor.clone(),
                device.clone(),
                Then { after: done, yes: true },
                note,
                asked(key, row),
            )),
            ProposedAct::Email { .. }
            | ProposedAct::Forward { .. }
            | ProposedAct::Changes { .. }
            | ProposedAct::Auth { .. }
            | ProposedAct::AuthSend { .. }
            | ProposedAct::AuthCalendar { .. }
            | ProposedAct::Secret { .. }
            | ProposedAct::Web { .. }
            | ProposedAct::Patch { .. }
            | ProposedAct::Drive { .. }
            | ProposedAct::CodingSession { .. }
            | ProposedAct::Afresh { .. }
            | ProposedAct::Noise { .. }
            | ProposedAct::Restore { .. }
            | ProposedAct::SignIn { .. }
            | ProposedAct::UnlockStore { .. }
            | ProposedAct::Erase { .. }
            | ProposedAct::Retract { .. }
            | ProposedAct::SignInCode { .. }
            | ProposedAct::GoogleClient { .. }
            | ProposedAct::GoogleSignIn { .. }
            | ProposedAct::CalendarEvent { .. }
            | ProposedAct::Connect { .. }
            | ProposedAct::Disconnect { .. }
            | ProposedAct::Grant { .. }
            | ProposedAct::Remember { .. }
            | ProposedAct::Consolidate { .. }
            // Only a device's registration is signed: the box asks no other card to be.
            | ProposedAct::Decision { .. } => Wants::Ui(ui.clone()),
        },
    }
}

const fn tap(note: String, always: bool) -> Answering {
    Answering::Tap {
        note,
        always,
        endorsement: None,
    }
}

/// What a card says of a tap whose answer never came: the box may have performed it, so the card
/// never says it was not done; its next reading of the card says what the box did.
pub(crate) fn unanswered(e: &str) -> String {
    format!(
        "No answer yet ({e}): the box may have done it, and this card says what it did once it \
         reads it again. Asking again never does it twice."
    )
}

fn asked_line<M>(shown: &Shown) -> Option<Node<M>> {
    match shown {
        Shown::Absent => None,
        Shown::Pending | Shown::Taken => Some(crate::chrome::inline_wait()),
        Shown::Unanswered { e } => Some(view! { Span "problem" [unanswered(e)] }),
        Shown::Refused { e } => Some(view! { Span "problem" [e.as_str()] }),
    }
}

fn button<M>(class: &str, label: &str, m: M) -> Node<M> {
    view! { Button {Type => "button", Class => class.to_owned()} @click(m) [label] }
}

fn changed(o: &ProposedObject) -> Option<Node<Ev>> {
    let changes = o.act.changes();
    (!changes.is_empty()).then(|| {
        let dash = |s: &str| {
            if s.is_empty() {
                "—".to_owned()
            } else {
                s.to_owned()
            }
        };
        let rows: Vec<Node<Ev>> = changes
            .iter()
            .flat_map(|c| {
                [
                    view! { Dt [c.field.as_str()] },
                    view! { Dd [
                        view! { Span "was" [dash(&c.before)] },
                        view! { Span "arrow" ["→"] },
                        view! { Span "now" [dash(&c.after)] },
                    ] },
                ]
            })
            .collect();
        view! { Dl "proposedchanges" [rows] }
    })
}

/// `new` marks a row the card it replaces did not ask for.
fn object_row(o: &ProposedObject, new: bool) -> Node<Ev> {
    let t = o.act.todo();
    let note = o.act.note().filter(|n| !n.is_empty());
    let class = format!(
        "proposedobject act-{}{}",
        o.act.word(),
        if new { " proposednew" } else { "" }
    );
    view! { Div {Class => class, Data("object") => o.position.to_string()} [
        view! { P "proposedhead" [
            view! { Span "proposedact" [digest::sentence(o)] },
            new.then(|| view! { Span "proposedfresh" ["new"] }),
        ] },
        (!t.body.is_empty()).then(|| para("proposedbody", t.body.as_str())),
        note.map(|n| para("proposednote", n)),
        changed(o),
        t.pending_todo.then(|| para("proposedpending", "This todo is not on the chain yet: another card adds it, and this one records an outcome for a todo with no content until that one is tapped.")),
        link("proposedlink", Place::Todo(&t.todo), "open the todo"),
    ] }
}

fn file_row(f: &CardFile) -> Node<Ev> {
    let opening = match &f.from {
        FileFrom::Repo { repo, path, at } => {
            view! { Span "proposalfilepath" [format!("{repo}: {path} at {}", at.get(..12).unwrap_or(at))] }
        }
        FileFrom::Mail { message } => link(
            "proposalfileopen",
            Place::Message(message),
            "open the message",
        ),
        FileFrom::Upload { id } => {
            view! { A "proposalfileopen" {Href => Place::Attachment(id).href()} ["open the file"] }
        }
        FileFrom::Kept {} => view! { Span "proposalfilepath" ["the copy you allowed once"] },
        FileFrom::Drive { path } => view! { Span "proposalfilepath" [path.as_str()] },
    };
    view! { Li "proposalfile" {Data("file") => &f.name} [
        view! { Span "proposalfilename" [f.name.as_str()] },
        view! { Span "proposalfilemeta" [format!("{} · {} · sha256 {}", f.media, f.size, f.sha256.get(..12).unwrap_or(&f.sha256))] },
        opening,
    ] }
}

fn source(text: &str, names: Names<'_>) -> Node<Ev> {
    match text.parse::<Reference>() {
        Ok(r) => crate::named::link(&r, "reflink proposalsource", names),
        Err(_) => viewtree::node::text(text),
    }
}

fn coding(s: &CodingSession, shown: &Shown, ui: &Ui, key: &Key, writes: bool) -> Node<Ev> {
    let (state, id, head): (&str, &str, String) = match s {
        CodingSession::Fired { id, at, .. } => ("fired", id, format!("Running since {at}")),
        CodingSession::Reported { id, branch, .. } => {
            ("reported", id, format!("Reported on {branch}"))
        }
        CodingSession::Merged { id, sha } => (
            "merged",
            id,
            format!("Merged at {}", sha.get(..12).unwrap_or(sha)),
        ),
        CodingSession::Dropped { id, reason } => ("dropped", id, format!("Dropped: {reason}")),
    };
    let lines = |f: &CodingFile| match (f.added, f.removed) {
        (Some(a), Some(r)) => format!("+{a} −{r}"),
        (None, _) | (_, None) => "binary".to_owned(),
    };
    let body: Vec<Node<Ev>> = match s {
        CodingSession::Fired { url, link, .. } => vec![
            view! { P [view! { A "codingurl" {Href => url} [url.as_str()] }] },
            view! { P "codinglink" ["Its branch carries ", view! { Code [link.as_str()] }] },
        ],
        CodingSession::Reported { report, stat, .. } => {
            let (files, added, removed) = stat.iter().fold((0, 0, 0), |(n, a, r), f| {
                (n + 1, a + f.added.unwrap_or(0), r + f.removed.unwrap_or(0))
            });
            vec![
                view! { Div "codingstat" [
                    para("codingtotal", format!("{files} file{}, +{added} −{removed}", suzatary_base::spelling::plural(files, "", "s"))),
                    view! { Ul "codingfiles" [stat.iter().map(|f| view! { Li [view! { Code [f.path.as_str()] }, " ", view! { Span "codinglines" [lines(f)] }] }).collect::<Vec<_>>()] },
                ] },
                view! { Pre "proposalbody codingreport" [report.as_str()] },
            ]
        }
        CodingSession::Merged { .. } | CodingSession::Dropped { .. } => Vec::new(),
    };
    let droppable = matches!(
        s,
        CodingSession::Fired { .. } | CodingSession::Reported { .. }
    );
    let idle = || {
        button(
            "act act-drop",
            "Dismiss",
            Ev::Open(Step::Saying {
                verb: "drop".to_owned(),
            }),
        )
    };
    let controls: Option<Vec<Node<Ev>>> = (writes && droppable).then(|| match shown {
        Shown::Pending | Shown::Taken => vec![crate::chrome::inline_wait()],
        Shown::Unanswered { e } => vec![view! { Span "problem" [unanswered(e)] }, idle()],
        Shown::Refused { e } => vec![view! { Span "problem" [e.as_str()] }, idle()],
        Shown::Absent
            if ui.step
                == (Step::Saying {
                    verb: "drop".to_owned(),
                }) =>
        {
            vec![
                reason(key, ui, "Why not? (done by hand, wrong task…)"),
                button("act act-drop confirming", "Dismiss", Ev::Drop),
                button("act act-keep", "Keep", Ev::Close),
            ]
        }
        Shown::Absent => vec![idle()],
    });
    view! { Section {Class => format!("codingsession codingsession-{state}"), Data("session") => id} [
        para("codinghead", head),
        body,
        controls.map(|c| view! { Div "proposalact-row" [c] }),
    ] }
}

fn reason(key: &Key, ui: &Ui, placeholder: &str) -> Node<Ev> {
    view! { Input "dismissreason" {Type => "text", Placeholder => placeholder, viewtree::Attr::Value => &ui.text, Data("field") => key.field("reason")} @input(Ev::Typed) }
}

fn yes_of<'a>(row: &'a ProposalRow, ui: &Ui) -> Option<(usize, &'a CardAnswer)> {
    let Step::Confirming { verb } = &ui.step else {
        return None;
    };
    row.card
        .answers
        .iter()
        .enumerate()
        .find(|(_, a)| &a.verb == verb && !matches!(a.asks, Asks::Now | Asks::Value { .. }))
}

fn control(n: usize, a: &CardAnswer, key: &Key) -> Node<Ev> {
    let class = format!("act act-{}", a.verb);
    match &a.asks {
        // The DOM owns the words and whether there are any: the browser submits the form only
        // while the field holds a character other than a space, and says what is missing. A
        // text field masked by the stylesheet, so no password manager takes the form for a
        // sign-in and offers to keep the value.
        Asks::Value { input } => view! { Form "proposalsecretfield" @submit(Ev::Yes(n)) [
            view! { Label "secretlabel" [
                view! { Span [input.as_str()] },
                view! { Input "secretvalue" {Type => "text", Autocomplete => "off", Autocapitalize => "none", Autocorrect => "off", Spellcheck => "false", Placeholder => "Paste it here", Required => true, Pattern => r".*\S.*", Data("field") => key.field("secret")} },
            ] },
            view! { Button {Type => "submit", Class => class} [a.label.as_str()] },
        ] },
        Asks::Now => {
            view! { Button {Type => "button", Class => class} @click(Ev::Yes(n)) [a.label.as_str()] }
        }
        Asks::Confirm { .. } | Asks::Always { .. } | Asks::Endorse { .. } => {
            view! { Button {Type => "button", Class => class} @click(Ev::Open(Step::Confirming { verb: a.verb.clone() })) [a.label.as_str()] }
        }
    }
}

fn readonly(d: Drawn<'_>) -> Node<Ev> {
    let readonly = match d.reach {
        Reach::Reads {
            key: Untrusted::Untrusted,
            ..
        } => Some(("This device is not trusted yet.", "Trust it →")),
        Reach::Reads {
            key: Untrusted::Revoked,
            ..
        } => Some((
            "This device's key was revoked.",
            "Put a new key in its place →",
        )),
        Reach::Reads {
            key: Untrusted::NotTheKey,
            ..
        }
        | Reach::Writes
        | Reach::Waits => None,
    };
    match readonly {
        Some((words, go)) => {
            view! { Div "proposaloutcome readonly" [words, " ", link("act act-trustit", Place::Settings(Section::Device), go)] }
        }
        None => view! { Div "proposaloutcome readonly" [d.row.card.readonly.as_str()] },
    }
}

fn idle(
    performing: &[CardAnswer],
    key: &Key,
    shown: &Shown,
    reply: Option<&Node<Ev>>,
) -> Vec<Node<Ev>> {
    let mut v: Vec<Node<Ev>> = asked_line(shown).into_iter().collect();
    v.extend(
        performing
            .iter()
            .enumerate()
            .filter(|(_, a)| !matches!(a.asks, Asks::Value { .. }))
            .map(|(n, a)| control(n, a, key)),
    );
    v.push(button(
        "act act-dismiss",
        "Dismiss",
        Ev::Open(Step::Saying {
            verb: "dismiss".to_owned(),
        }),
    ));
    v.extend(reply.cloned());
    v
}

/// What a card's act row draws.
enum Acting<'a> {
    Settled,
    Readonly,
    Waiting,
    /// The owner's tap is in the replica and no response answers it: what is said of where it is.
    Tapped(String),
    Confirming(usize, &'a CardAnswer),
    Saying,
    Idle,
}

/// Where the owner's tap stands, from the replica's objects alone.
fn tapped_line(row: &ProposalRow, offsets: &[Offset]) -> Option<String> {
    match &row.tapped {
        TapDrawn::Held { at } => Some(format!("Tapped {} · not at the box yet", when(offsets, at))),
        TapDrawn::AtBox { at } => Some(format!("Tapped {} · at the box", when(offsets, at))),
        TapDrawn::Quiet {} | TapDrawn::Refused { .. } => None,
    }
}

fn acting<'a>(d: Drawn<'a>, ui: &Ui, shown: &Shown) -> Acting<'a> {
    let row = d.row;
    if !answerable(row.state) {
        Acting::Settled
    } else if !matches!(d.reach, Reach::Writes) {
        Acting::Readonly
    } else if shown.waits() {
        Acting::Waiting
    } else if let Some(line) = tapped_line(row, d.offsets) {
        Acting::Tapped(line)
    } else {
        match (
            yes_of(row, ui).filter(|_| row.card.problem.is_empty()),
            &ui.step,
        ) {
            (Some((n, a)), _) => Acting::Confirming(n, a),
            (None, Step::Saying { verb }) if verb == "dismiss" => Acting::Saying,
            (None, Step::Idle | Step::Confirming { .. } | Step::Saying { .. }) => Acting::Idle,
        }
    }
}

/// The field of the answer that asks a value: drawn while the card stands and the login writes,
/// hidden while the card asks nothing, so it is never drawn anew under a standing card.
fn asked_value(d: Drawn<'_>, acting: &Acting<'_>, key: &Key) -> Option<Node<Ev>> {
    let card = &d.row.card;
    let asking = matches!(acting, Acting::Idle) && card.problem.is_empty();
    (answerable(d.row.state) && matches!(d.reach, Reach::Writes))
        .then(|| {
            card.answers
                .iter()
                .enumerate()
                .find(|(_, a)| matches!(a.asks, Asks::Value { .. }))
        })
        .flatten()
        .map(|(n, a)| view! { Div "proposalask" {Hidden => !asking} [control(n, a, key)] })
}

fn acts(
    d: Drawn<'_>,
    acting: &Acting<'_>,
    ui: &Ui,
    key: &Key,
    shown: &Shown,
    reply: Option<&Node<Ev>>,
) -> Option<Node<Ev>> {
    let row = d.row;
    let card = &row.card;
    let parts: Vec<Node<Ev>> = match acting {
        Acting::Settled => {
            let checking = (row.state == ProposalState::Unknown
                && matches!(d.reach, Reach::Writes))
            .then(|| {
                let line = asked_line(shown);
                if shown.waits() {
                    vec![line]
                } else {
                    vec![
                        line,
                        Some(button("act act-acknowledge", &card.check, Ev::Acknowledge)),
                    ]
                }
            });
            return (checking.is_some() || reply.is_some())
                .then(|| view! { Div "proposalact-row" [checking, reply.cloned()] });
        }
        Acting::Readonly => return Some(readonly(d)),
        Acting::Waiting => {
            return Some(view! { Div "proposalact-row" [asked_line(shown), reply.cloned()] });
        }
        Acting::Tapped(line) => {
            return Some(
                view! { Div "proposalact-row" [view! { Span "proposaltapped" [line.as_str()] }, reply.cloned()] },
            );
        }
        Acting::Confirming(n, a) => {
            let (question, yes) = match &a.asks {
                Asks::Confirm { question, yes }
                | Asks::Always { question, yes }
                | Asks::Endorse { question, yes } => (question.as_str(), yes.as_str()),
                Asks::Now | Asks::Value { .. } => ("", ""),
            };
            vec![
                view! { Span "proposalconfirm" [question] },
                button(&format!("act act-{} confirming", a.verb), yes, Ev::Yes(*n)),
                button("act act-cancelsend", "No", Ev::Close),
                view! { Input "noteline" {Type => "text", Placeholder => "Why, or what next", viewtree::Attr::AriaLabel => "Why, or what next", viewtree::Attr::Value => &ui.text, Data("field") => key.field("note")} @input(Ev::Typed) },
            ]
        }
        Acting::Saying => vec![
            reason(key, ui, "Why not? (wrong person, already sent, not yet…)"),
            button("act act-dismiss confirming", "Dismiss", Ev::Dismiss),
            button("act act-canceldismiss", "Keep", Ev::Close),
        ],
        Acting::Idle => {
            let performing: &[CardAnswer] = if card.problem.is_empty() {
                &card.answers
            } else {
                &[]
            };
            idle(performing, key, shown, reply)
        }
    };
    Some(view! { Div "proposalact-row" [parts] })
}

/// At most `fit` of `parties`; past it, all but one fewer, and how many more.
fn named(parties: &[String], fit: usize) -> String {
    let shown = if parties.len() > fit {
        fit.saturating_sub(1).max(1)
    } else {
        parties.len()
    };
    let (named, more) = parties.split_at(shown);
    match (named, more.len()) {
        ([], _) => String::new(),
        ([one], 0) => one.clone(),
        ([rest @ .., last], 0) => format!("{} and {last}", rest.join(", ")),
        (named, more) => format!("{} and {more} more", named.join(", ")),
    }
}

/// Who the act reaches, said on the closed card: recipients first, then the subject.
fn reaches(reaches: &Reaches) -> Option<Node<Ev>> {
    match reaches {
        Reaches::Nobody {} => None,
        Reaches::Mail {
            from,
            to,
            cc,
            subject,
        } => {
            let (lead, subject) = match subject {
                Subject::New { subject } => ("To", subject),
                Subject::Reply { thread } => ("Reply to", thread),
                Subject::Forward { subject } => ("Forward to", subject),
            };
            let subject = if subject.trim().is_empty() {
                NO_SUBJECT
            } else {
                subject.as_str()
            };
            let part = |lead: &str, class: &str, text: String| -> Vec<Node<Ev>> {
                vec![
                    view! { Span "reacheslead" [lead] },
                    viewtree::node::text(" "),
                    view! { Span {Class => class.to_owned()} [text] },
                ]
            };
            let cc = (!cc.is_empty()).then(|| {
                let mut cc = part("Cc", "reachescc", named(cc, CC_FIT));
                cc.insert(0, viewtree::node::text(" · "));
                cc
            });
            let mut from = part("from", "reachesfrom", from.clone());
            from.insert(0, viewtree::node::text(" · "));
            Some(view! { P "proposalreaches" [
                part(lead, "reachesto", named(to, TO_FIT)),
                cc,
                " · ",
                view! { Span "reachessubject" [subject] },
                from,
            ] })
        }
    }
}

/// What the closed card says for a subject with no words.
pub const NO_SUBJECT: &str = "(no subject)";
/// How many recipients the closed card names before it counts the rest.
pub const TO_FIT: usize = 3;
/// How many copies the closed card names before it counts the rest.
pub const CC_FIT: usize = 2;

fn details(d: Drawn<'_>, ui: &Ui, carried: usize) -> Node<Ev> {
    let row = d.row;
    let card = &row.card;
    view! { Details "proposaldetails" {Open => ui.details} @toggle(Ev::Details) [
        view! { Summary ["Details"] },
        view! { Div "proposalsources" [
            view! { Span "proposallabel" ["Because of"] },
            row.sources.iter().map(|s| source(&s.to_string(), d.names)).collect::<Vec<_>>(),
        ] },
        card.fields.iter().map(|f| view! { Div "proposalfield" [
            view! { Span "proposallabel" [f.label.as_str()] },
            view! { Span "proposalvalue" [f.value.as_str()] },
        ] }).collect::<Vec<_>>(),
        (!card.body.is_empty()).then(|| prose(Tag::Pre, "proposalbody", &card.body, None, Chips::Conversation(d.conversation))),
        (!card.files.is_empty()).then(|| view! { Ul "proposalfiles" [card.files.iter().map(file_row).collect::<Vec<_>>()] }),
        (!card.rows.is_empty()).then(|| view! { Div "proposedchangeset" [card.rows.iter().map(|o| object_row(o, row.revises.is_some() && o.position > carried)).collect::<Vec<_>>()] }),
    ] }
}

/// What the page asked of the card and what the replica holds of its tap, as one line.
fn shown(d: Drawn<'_>, index: u32, signed: &str) -> Shown {
    let asked = d.intents.about(
        |a| matches!(a, Act::Answer { at, .. } if at.conversation == d.conversation && at.index == index),
        |a| matches!(a, Act::Answer { at, .. } if at.from != signed),
    );
    // A tap the box refused at its door is drawn like an ask it refused, until the person taps again.
    match (asked, &d.row.tapped) {
        (Shown::Absent, TapDrawn::Refused { why, .. }) => Shown::Refused {
            e: format!("Not taken by the box: {why}"),
        },
        (shown, _) => shown,
    }
}

/// A card's parts in their places, each present or not.
type Parts = Vec<Option<Node<Ev>>>;

fn view(d: Drawn<'_>, ui: &Ui, key: &Key) -> (Vec<(viewtree::Attr, String)>, Parts) {
    let row = d.row;
    let card = &row.card;
    let signed = signature(row);
    let shown = shown(d, key.index, &signed);
    let writes = matches!(d.reach, Reach::Writes);
    let tag = match d.placed {
        Placed::Setup => None,
        Placed::Conversation | Placed::Inbox(_) | Placed::Settings => asker_tag(&card.by),
    };
    let context = match d.placed {
        Placed::Inbox(title) => Some(link(
            "proposalfrom",
            Place::conversation(d.conversation),
            title,
        )),
        Placed::Conversation | Placed::Setup | Placed::Settings => None,
    };
    let reply = match d.placed {
        Placed::Conversation | Placed::Inbox(_) | Placed::Setup => {
            Some(button("act act-replyto", "Reply", Ev::Reply))
        }
        Placed::Settings => None,
    };
    let carried = row.revises.map_or(0, |r| r.carried);
    let revises = (carried > 0 && carried < card.rows.len()).then(|| para("proposalrevises", format!("Replaces an earlier card: the first {carried} of these were asked before, the rows marked new are not.")));
    let overview = (!card.rows.is_empty()).then(|| {
        let (line, flags) = digest::lines(&card.rows);
        view! { Div "diffoverview" [
            para("diffline", line),
            flags.into_iter().map(|f| para("diffflag", f)).collect::<Vec<_>>(),
        ] }
    });
    let details = details(d, ui, carried);
    let outcome =
        (row.state != ProposalState::Standing).then(|| para("proposaloutcome", said(row)));
    let acting = acting(d, ui, &shown);
    let asked = asked_value(d, &acting, key);
    let acts = acts(d, &acting, ui, key, &shown, reply.as_ref());
    let session = (!answerable(row.state))
        .then(|| {
            row.coding
                .as_ref()
                .map(|s| coding(s, &shown, ui, key, writes))
        })
        .flatten();
    let class = format!(
        "proposal proposal-{} proposal-act-{}",
        word(&row.state),
        tag_of(&row.act, "kind")
    );
    let class = if d.opened {
        format!("{class} opened")
    } else {
        class
    };
    let attrs = vec![
        (Class, class),
        (Data("field"), key.field("card")),
        (Data("proposal"), row.index.to_string()),
        (Data("conversation"), d.conversation.to_owned()),
        (Data("key"), key.print()),
    ];
    let parts: Vec<Option<Node<Ev>>> = vec![
        Some(view! { Div "proposalhead" [
            view! { Span "proposalact" [card.title.as_str()] },
            tag.map(|(text, tip)| view! { Span "proposaltag" {Title => tip} [text] }),
            context,
        ] }),
        reaches(&card.reaches),
        Some(para("proposalwhy", row.why.as_str())),
        revises,
        row.announced
            .as_deref()
            .map(|a| prose(Tag::P, "proposalannounced", a, Some((crate::part::Who::Box, d.names)), Chips::None)),
        (!card.sentence.is_empty()).then(|| para("proposalbody", card.sentence.as_str())),
        overview,
        card.link.as_ref().and_then(|l| match l {
            CardLink::Page { label, href } => {
                Some(view! { A "act act-help proposallink" {Href => href} [label.as_str()] })
            }
            CardLink::Fix { label, .. } => writes.then(|| {
                view! { Button "act act-fix proposallink" {Type => "button"} @click(Ev::Fix) [label.as_str()] }
            }),
        }),
        (!card.problem.is_empty()).then(|| {
            para(
                "problem proposalproblem",
                format!("This changeset no longer applies: {}", card.problem),
            )
        }),
        Some(details),
        outcome,
        session,
        asked,
        acts,
    ];
    (attrs, parts)
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Asking {
    Act {
        key: Key,
        then: Then,
        signed: String,
    },
    /// `at.from`: the row's signature at the tap.
    Endorse {
        key: Key,
        then: Then,
        note: String,
        at: Asked,
    },
}

viewtree::kinded!(Asking: Act, Endorse);

/// Each card's own register, read while the card is drawn and not once it goes.
pub(crate) fn listening<'a, H, A, S>(
    rows: impl IntoIterator<Item = (&'a str, &'a ProposalRow)> + 'a,
    hold: fn(Key) -> H,
) -> impl Iterator<Item = crate::runtime::Listens<H, A, S>> + 'a
where
    H: 'a,
{
    rows.into_iter().map(move |(conversation, row)| {
        let key = Key::of(conversation, row);
        let register = key.register();
        prosopon::watch(hold(key), register)
    })
}

pub(crate) fn effects<A>(
    outs: Vec<Out>,
    ask: impl Fn(Asking) -> A,
) -> (Vec<crate::runtime::Effect<A>>, Vec<Key>) {
    use crate::runtime::Effect;
    let mut effects = Vec::new();
    let mut replies = Vec::new();
    for o in outs {
        match o {
            Out::Keep(register, value) => {
                effects.push(Effect::Other(AppEffect::Keep { register, value }));
            }
            Out::Act(key, act, secret, then) => {
                let signed = match &act {
                    Act::Answer { at, .. } => at.from.clone(),
                    Act::Rename { .. }
                    | Act::Forget { .. }
                    | Act::Erase { .. }
                    | Act::Topic { .. }
                    | Act::Seal { .. }
                    | Act::Lifecycle { .. } => String::new(),
                };
                effects.push(Effect::Other(AppEffect::Act {
                    ask: ask(Asking::Act { key, then, signed }),
                    act,
                    secret,
                    told: crate::runtime::Told::Held,
                }));
            }
            Out::Endorse(key, actor, device, then, note, at) => {
                effects.push(Effect::Other(AppEffect::Endorse {
                    ask: ask(Asking::Endorse {
                        key,
                        then,
                        note,
                        at,
                    }),
                    actor,
                    key: device,
                }));
            }
            Out::Reply(key) => replies.push(key),
            Out::Focus(field) => effects.push(Effect::Focus { field }),
            Out::Toast(words) => effects.push(Effect::Toast { words }),
            Out::Go(href) => effects.push(Effect::Go { href }),
            Out::Leave(href) => effects.push(Effect::Leave { href }),
        }
    }
    (effects, replies)
}

impl Cards {
    /// A lost answer whose row already moved is said at once.
    pub(crate) fn asked<'a>(
        &mut self,
        asking: Asking,
        a: Answer,
        row: impl Fn(&Key) -> Option<&'a ProposalRow>,
    ) -> Vec<Out> {
        match asking {
            Asking::Act { key, then, signed } => {
                let mut out = self.answered(&key, &signed, &then, a);
                out.extend(self.settled(row));
                out
            }
            Asking::Endorse {
                key,
                then,
                note,
                at,
            } => Cards::endorsed(&key, at, note, then, a),
        }
    }

    /// Taps the link's card again with the link it was last tapped with.
    #[must_use]
    pub(crate) fn resend(link: &Key, row: &ProposalRow) -> Out {
        let done = row
            .card
            .answers
            .iter()
            .find(|a| matches!(a.asks, Asks::Value { .. }))
            .map_or_else(String::new, |a| a.done.clone());
        let done = After::toast(done);
        Out::Act(
            link.clone(),
            Act::Answer {
                at: asked(link, row),
                answer: tap(String::new(), false),
            },
            Secret::Kept { kept: link.print() },
            Then {
                after: done,
                yes: false,
            },
        )
    }
}

#[must_use]
pub(crate) fn taken(a: &Answer) -> bool {
    matches!(
        answered::<Outcome>(a.clone()),
        Ok(Outcome::Answered {
            answer: Said::Taken,
            ..
        })
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use viewtree::Text;

    /// A card's state is kept on the device, so a copy that an older build kept must still read.
    #[test]
    fn a_kept_card_state_reads_as_it_was_kept() {
        let kept = |v: serde_json::Value| opaque::typed::<Ui>(&v);
        let saying = kept(
            json!({"step": {"type": "Saying", "verb": "drop"}, "text": "no", "details": true}),
        );
        assert_eq!(
            saying.expect("a state kept before"),
            Ui {
                step: Step::Saying {
                    verb: "drop".to_owned()
                },
                text: "no".to_owned(),
                details: true
            }
        );
        assert!(kept(json!({"step": {"type": "Idle"}, "text": "", "details": false})).is_ok());
        assert!(kept(json!({"step": "Idle"})).is_err());
    }

    /// A row of the sign-in card at `state`, with `outcome`.
    fn row(state: &str, outcome: &str) -> ProposalRow {
        serde_json::from_value(serde_json::json!({
            "index": 0, "proposal": "p0", "tapped": {"kind": "quiet"},
            "act": {"kind": "auth", "account": "ada@example.test", "sentence": "Sign in."},
            "why": "Because", "sources": ["todo:life/renewcard"], "at": "2026-11-13T09:00:00",
            "state": state, "outcome": outcome, "tries": 0, "turn": 1, "coding": null,
            "announced": null, "revises": null,
            "card": {"title": "Sign in", "by": {"kind": "setup"}, "sentence": "Sign in.",
                "fields": [], "body": "", "rows": [], "files": [], "problem": "",
                "answers": [], "uncertain": "", "check": "", "failed": "Not done",
                "readonly": "", "link": null, "reaches": {"kind": "nobody"}}
        }))
        .expect("a row")
    }

    /// A tap whose answer never came is never said not to be done, since the box may still
    /// perform it; the card's next reading, once the box's state moved, says what it did.
    #[test]
    fn a_tap_whose_answer_was_lost_is_said_by_the_card_s_next_reading() {
        let line = asked_line::<()>(&Shown::Unanswered {
            e: "signal timed out".to_owned(),
        })
        .expect("a line");
        let seen = format!("{:?}", viewtree::dom::fresh(&line));
        assert!(seen.contains("may have done it"), "{seen}");
        assert!(!seen.contains("not done"), "{seen}");

        let key = Key {
            conversation: "setup".to_owned(),
            index: 0,
        };
        let standing = row("standing", "");
        let mut cards = Cards::default();
        let then = Then {
            after: After::toast("sign-in started"),
            yes: true,
        };
        let lost = cards.answered(
            &key,
            &signature(&standing),
            &then,
            Answer::Done {
                body: Text::printed(&serde_json::json!({"type": "Answered", "answer": {"type": "Lost", "e": "signal timed out"}, "held": true})),
            },
        );
        assert!(
            lost.is_empty(),
            "nothing is said before the card reads again"
        );
        let started = row("started", "started at 09:00, open until 09:30");
        assert_eq!(
            cards.settled(|_| Some(&started)),
            vec![Out::Toast(
                "Running: started at 09:00, open until 09:30".to_owned()
            )]
        );
        assert!(cards.settled(|_| Some(&started)).is_empty(), "said once");
    }
}
