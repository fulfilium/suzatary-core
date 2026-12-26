//! A proposal card, drawn the same in a conversation, the Inbox and Settings. Its text is set as
//! text, a yes is confirmed by a second press, and a tap carries an index, never a body.

use crate::part::Tag;
use prosopon::ToastKind;
use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use prodrome_json::FromJson;
use serde::Serialize;
use suzatary_base::opaque;
use suzatary_base::reference::Reference;
use suzatary_inbox::wire::inbox::{
    Asker, Asks, CardAnswer, CardFile, CardLink, CodingFile, CodingSession, FileFrom, FixThen,
    ProposedAct, ProposedObject, Reaches, Subject,
};
use suzatary_topics::wire::topics::{CardStanding, Decided, ProposalRow, ProposalState};
use viewtree::Attr::{Class, Data, Hidden, Href, Title, Type};
use viewtree::node::slot;
use viewtree::state::ObjectKey;
use viewtree::{Node, view};

use crate::chrome::{Chips, link, para, prose};
use crate::digest;
use crate::erasure;
use crate::form::{self, SECRET};

use crate::named::Names;
use crate::pending::Pending;
use crate::places::Place;
use crate::runtime::{
    Act, Answering, AppEffect, Asked, Kept, Local, Reach, Register, Secret, Untrusted, pressed,
};
use crate::settings::Section;
use crate::todoparts::field_word;
use crate::zone::{Offset, when};
use components::{Disclosure, Field, Fold, Folds, Heard, Said, Typed};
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

/// A fold of a card, named by the card.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum CardFold {
    Details(Key),
    /// What an erase card's words are held by.
    Erasure(Key),
}

impl fmt::Display for CardFold {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CardFold::Details(key) => write!(f, "details:{}", key.print()),
            CardFold::Erasure(key) => write!(f, "erasure:{}", key.print()),
        }
    }
}

impl FromStr for CardFold {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, ()> {
        let (fold, key) = s.split_once(':').ok_or(())?;
        let (conversation, index) = key.rsplit_once('/').ok_or(())?;
        let key = Key {
            conversation: conversation.to_owned(),
            index: index.parse().map_err(|_| ())?,
        };
        match fold {
            "details" => Ok(CardFold::Details(key)),
            "erasure" => Ok(CardFold::Erasure(key)),
            _ => Err(()),
        }
    }
}

/// A card's state on this device; a value's words are its field's alone, in the DOM.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, FromJson)]
pub(crate) struct Ui {
    step: Step,
    text: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Entry {
    #[default]
    Empty,
    Refused,
    Filled,
}

impl Entry {
    fn of(words: &str) -> Self {
        if words.trim().is_empty() {
            Entry::Empty
        } else {
            Entry::Filled
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ev {
    Open(Step),
    Typed(String),
    Entered(Entry),
    Close,
    /// The details take this fold.
    Details(Fold),
    /// The erase list takes this fold.
    Erasure(Fold),
    Yes(usize),
    Dismiss,
    Drop,
    Reply,
    Fix,
    /// Drops a decision the device keeps and could not write.
    LetGo,
}

/// What the page does with a tap once the device holds it. A tap that took says nothing: the
/// card leaves, or it comes back with words.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Then {
    /// A link's card follows a yes by sending the link again.
    pub yes: bool,
}

/// What becomes of a value typed on a card once its tap sent it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Value {
    Once,
    /// The tab keeps it, since [`Cards::resend`] may send it again.
    Again,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Out {
    Keep(Register, serde_json::Value),
    Act(Key, Act, Secret, Then),
    /// Sign the registration of a key, then tap the card.
    Endorse(Key, String, String, Then, String, Asked),
    Reply(Key),
    Focus(String),
    /// Brings the element marked `data-field` into the middle of the window.
    Reveal(String),
    Toast(ToastKind, String),
    Offer(String, Key, u64),
    Go(String),
}

impl Out {
    /// The card whose typed value this asks the tab to keep.
    pub(crate) fn kept(&self) -> Option<&Key> {
        match self {
            Self::Act(key, _, Secret::Field { keep: Some(_), .. }, _) => Some(key),
            Self::Act(..)
            | Self::Keep(..)
            | Self::Endorse(..)
            | Self::Reply(_)
            | Self::Focus(_)
            | Self::Reveal(_)
            | Self::Toast(..)
            | Self::Offer(..)
            | Self::Go(_) => None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Cards {
    uis: BTreeMap<Key, Ui>,
    /// What the page knows of the words in a secret's field, and never the words: the tap reads them from the field.
    /// `Refused` is an empty field that a tap met, until something is typed. Kept in memory only.
    entries: BTreeMap<Key, Entry>,
    /// The details the viewer opened or shut.
    details: Folds<CardFold, 256>,
    /// Fixes the page sent: each goes on once its card has moved, since the place it goes on to is
    /// served only once the box has performed it.
    following: BTreeMap<Key, Follow>,
    /// The answers the page sent that its row does not show a standing for yet.
    made: BTreeMap<Key, Made>,
    /// The cards this tab said yes to, each with its row's `tries` and state at the tap. A yes the
    /// device did not keep is taken out again.
    said_yes: BTreeMap<Key, (u32, ProposalState)>,
}

/// A fix, with the card's signature when it was tapped.
#[derive(Debug, Clone)]
struct Follow {
    was: String,
    go: String,
}

/// What the page knows of an answer it sent, until the row says where the decision stands.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Made {
    /// The journal kept it, and the row does not say so yet.
    Kept,
    /// The journal would not keep it, in its own words.
    Unkept(String),
}

/// Where the decision on a card stands, as the card draws it: the row's standing, or what the page
/// knows while the row has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Stance<'a> {
    Undecided,
    Made,
    Unkept(&'a str),
    Journal(&'a CardStanding),
}

impl Stance<'_> {
    /// The decision took: the card has nothing more to ask.
    pub(crate) const fn took(&self) -> bool {
        match self {
            Stance::Made
            | Stance::Journal(
                CardStanding::Held { .. }
                | CardStanding::Kept {}
                | CardStanding::Sending {}
                | CardStanding::AwaitingTrust {}
                | CardStanding::Taken {},
            ) => true,
            Stance::Undecided
            | Stance::Unkept(_)
            | Stance::Journal(CardStanding::Unmade {} | CardStanding::Refused { .. }) => false,
        }
    }
}

/// The card as its row showed it.
fn asked(key: &Key, row: &ProposalRow) -> Asked {
    Asked {
        conversation: key.conversation.clone(),
        index: key.index,
        proposal: row.proposal.clone(),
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
        ProposalState::Looked => o.clone(),
        ProposalState::Failed | ProposalState::Refused => {
            format!("{}, {}: {o}", p.card.failed, tried(p.tries))
        }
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
pub const fn is_setup(a: &Asker) -> bool {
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

/// Which of a card's folds are open.
#[derive(Debug, Clone, Copy)]
struct Opened {
    details: Fold,
    erasure: Fold,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Drawn<'a> {
    pub(crate) conversation: &'a str,
    pub(crate) row: &'a ProposalRow,
    pub(crate) placed: Placed<'a>,
    pub(crate) reach: &'a Reach,
    pub(crate) offsets: &'a [Offset],
    pub(crate) names: Names<'a>,
    pub(crate) opened: bool,
}

impl Cards {
    fn folds_of(&self, key: &Key) -> Opened {
        Opened {
            details: self.details.of(&CardFold::Details(key.clone()), Fold::Shut),
            erasure: self.details.of(&CardFold::Erasure(key.clone()), Fold::Shut),
        }
    }

    /// The cards whose details are open, as the restore shelf names them.
    pub(crate) fn open_names(&self) -> Vec<String> {
        self.details.open_names()
    }

    /// Opens the details that `names` print.
    pub(crate) fn open_named(&mut self, names: &[String]) {
        self.details.open_named(names).ok();
    }

    fn entry(&self, key: &Key) -> Entry {
        self.entries.get(key).copied().unwrap_or_default()
    }

    fn ui(&self, key: &Key) -> Ui {
        self.uis.get(key).cloned().unwrap_or_default()
    }

    /// A fix goes on once its card moves, and an answer the row now stands for is the row's to say.
    pub(crate) fn settled<'a>(
        &mut self,
        row: impl Fn(&Key) -> Option<&'a ProposalRow>,
    ) -> Vec<Out> {
        self.made
            .retain(|k, _| !row(k).is_some_and(|r| matches!(r.decided, Decided::Decided { .. })));
        let mut out = Vec::new();
        for (k, follow) in std::mem::take(&mut self.following) {
            if row(&k).is_some_and(|r| signature(r) != follow.was) {
                out.push(Out::Go(follow.go));
            } else {
                self.following.insert(k, follow);
            }
        }
        out
    }

    /// Where the decision on the card stands, as the card draws it.
    pub(crate) fn stance<'a>(&'a self, key: &Key, row: &'a ProposalRow) -> Stance<'a> {
        match (&row.decided, self.made.get(key)) {
            (Decided::Decided { standing }, _) => Stance::Journal(standing),
            (Decided::Undecided {}, Some(Made::Kept)) => Stance::Made,
            (Decided::Undecided {}, Some(Made::Unkept(words))) => Stance::Unkept(words),
            (Decided::Undecided {}, None) => Stance::Undecided,
        }
    }

    pub(crate) fn held(&mut self, key: Key, v: &serde_json::Value) {
        self.uis
            .insert(key, opaque::typed::<Ui>(v).unwrap_or_default());
    }

    pub(crate) fn update(
        &mut self,
        key: &Key,
        row: &ProposalRow,
        ev: Ev,
        value: Value,
    ) -> Vec<Out> {
        match &ev {
            Ev::Details(to) => {
                self.details.set(CardFold::Details(key.clone()), *to).ok();
                return Vec::new();
            }
            Ev::Erasure(to) => {
                self.details.set(CardFold::Erasure(key.clone()), *to).ok();
                return Vec::new();
            }
            Ev::Open(Step::Confirming { .. }) => {
                self.details
                    .set(CardFold::Details(key.clone()), Fold::Open)
                    .ok();
                self.details
                    .set(CardFold::Erasure(key.clone()), Fold::Shut)
                    .ok();
            }
            Ev::Entered(entry) => {
                self.entries.insert(key.clone(), *entry);
                return Vec::new();
            }
            Ev::Yes(n) if asks_value(row, *n) && self.entry(key) != Entry::Filled => {
                self.entries.insert(key.clone(), Entry::Refused);
                return Vec::new();
            }
            _ => {}
        }
        let was = self.ui(key);
        let rest = Ui::default();
        let (ui, out) = match wants(key, row, &was, ev, value) {
            Wants::Ui(ui) => (ui, Vec::new()),
            Wants::Out(o) => (was.clone(), o),
            Wants::Answer(answer, go, secret) => {
                self.entries.remove(key);
                let yes = matches!(answer, Answering::Tap { .. });
                if yes {
                    self.said_yes.insert(key.clone(), (row.tries, row.state));
                }
                let at = asked(key, row);
                let hold_ms = millis(hold(&row.act, &answer));
                self.made.remove(key);
                if let Some(href) = &go {
                    self.following.insert(
                        key.clone(),
                        Follow {
                            was: signature(row),
                            go: href.clone(),
                        },
                    );
                }
                let notice = held_notice(key, row, &answer, hold_ms);
                let then = Then { yes };
                (
                    rest,
                    std::iter::once(Out::Act(
                        key.clone(),
                        Act::Answer {
                            at,
                            answer,
                            hold_ms,
                        },
                        secret,
                        then,
                    ))
                    .chain(notice)
                    .collect(),
                )
            }
            Wants::Endorse(o) => {
                self.said_yes.insert(key.clone(), (row.tries, row.state));
                (rest, vec![o])
            }
        };
        let mut out = out;
        if was.step != ui.step {
            match ui.step {
                Step::Saying { .. } => out.push(Out::Focus(key.field("reason"))),
                // The question sits below the details this step opens, and a composer can cover it.
                Step::Confirming { .. } => out.push(Out::Reveal(key.field("act"))),
                Step::Idle => {}
            }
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

    /// The registration signed, the card is tapped; a signature that failed is said on the card.
    pub(crate) fn endorsed(
        &mut self,
        key: &Key,
        (at, note, then): (Asked, String, Then),
        a: Answer,
    ) -> Vec<Out> {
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
                    hold_ms: millis(HOLD),
                },
                Secret::None,
                then,
            )],
            Err(e) => {
                self.said_yes.remove(key);
                self.made.insert(key.clone(), Made::Unkept(e));
                Vec::new()
            }
        }
    }

    /// An answer the device kept says nothing. One it did not keep is said on the card, which
    /// keeps its buttons; where the card no longer asks (a decision let go), it is a toast.
    pub(crate) fn answered<'a>(
        &mut self,
        key: &Key,
        a: Answer,
        row: impl Fn(&Key) -> Option<&'a ProposalRow>,
    ) -> Vec<Out> {
        match answered::<Kept>(a) {
            Ok(Kept {}) => {
                // The card leaves once the device holds the answer, which is after the page has read its field.
                if row(key).is_some_and(|r| matches!(r.decided, Decided::Undecided {})) {
                    self.made.insert(key.clone(), Made::Kept);
                }
                Vec::new()
            }
            Err(e) => {
                self.following.remove(key);
                self.said_yes.remove(key);
                if row(key).is_some_and(|r| matches!(r.decided, Decided::Undecided {})) {
                    self.made.insert(key.clone(), Made::Unkept(e));
                    Vec::new()
                } else {
                    self.made.remove(key);
                    vec![Out::Toast(ToastKind::Error, e)]
                }
            }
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
        let (attrs, parts) = view(
            d,
            &self.ui(&key),
            self.entry(&key),
            &key,
            &self.stance(&key, d.row),
            self.folds_of(&key),
        );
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
    Out(Vec<Out>),
    Answer(Answering, Option<String>, Secret),
    Endorse(Out),
}

/// What a dismissal or a drop with no reason says: it is not sent, and the field asks for one.
const WHY_FIRST: &str = "Say why first: the reason goes with your answer.";

fn wants(key: &Key, row: &ProposalRow, ui: &Ui, ev: Ev, value: Value) -> Wants {
    let performing: &[CardAnswer] = if row.card.problem.is_empty() {
        &row.card.answers
    } else {
        &[]
    };
    let note = || ui.text.trim().to_owned();
    let reason = |answer: fn(String) -> Answering| {
        let r = note();
        if r.is_empty() {
            Wants::Out(vec![
                Out::Focus(key.field("reason")),
                Out::Toast(ToastKind::Error, WHY_FIRST.to_owned()),
            ])
        } else {
            Wants::Answer(answer(r), None, Secret::None)
        }
    };
    match ev {
        Ev::Open(step) => Wants::Ui(Ui {
            step,
            text: String::new(),
        }),
        Ev::Typed(text) => Wants::Ui(Ui { text, ..ui.clone() }),
        Ev::Close => Wants::Ui(Ui::default()),
        Ev::Details(_) | Ev::Erasure(_) | Ev::Entered(_) => Wants::Ui(ui.clone()),
        Ev::Yes(n) => match performing.get(n) {
            Some(a) => yes(key, row, a, ui, value),
            None => Wants::Ui(ui.clone()),
        },
        Ev::Dismiss => reason(|reason| Answering::Dismiss { reason }),
        Ev::Drop => reason(|reason| Answering::Drop { reason }),
        Ev::Reply => Wants::Out(vec![Out::Reply(key.clone())]),
        Ev::LetGo => Wants::Out(vec![Out::Act(
            key.clone(),
            Act::LetGo {
                at: asked(key, row),
            },
            Secret::None,
            Then { yes: false },
        )]),
        Ev::Fix => match &row.card.link {
            Some(CardLink::Fix { then, .. }) => Wants::Answer(
                Answering::Fix,
                match then {
                    FixThen::Place { href } => Some(href.clone()),
                },
                Secret::None,
            ),
            Some(CardLink::Page { .. }) | None => Wants::Ui(ui.clone()),
        },
    }
}

/// Whether the answer at `n` takes a value from its field.
fn asks_value(row: &ProposalRow, n: usize) -> bool {
    row.card.problem.is_empty()
        && matches!(
            row.card.answers.get(n).map(|a| &a.asks),
            Some(Asks::Value { .. })
        )
}

fn yes(key: &Key, row: &ProposalRow, a: &CardAnswer, ui: &Ui, value: Value) -> Wants {
    let note = ui.text.trim().to_owned();
    match &a.asks {
        Asks::Now => Wants::Answer(tap(String::new(), false), None, Secret::None),
        Asks::Value { .. } => Wants::Answer(
            tap(String::new(), false),
            None,
            Secret::Field {
                field: key.field("secret"),
                keep: match value {
                    Value::Once => None,
                    Value::Again => Some(key.print()),
                },
            },
        ),
        Asks::Confirm { .. } => Wants::Answer(tap(note, false), None, Secret::None),
        Asks::Always { .. } => Wants::Answer(tap(note, true), None, Secret::None),
        Asks::Endorse { .. } => match &row.act {
            ProposedAct::Device { actor, key: device, .. } => Wants::Endorse(Out::Endorse(
                key.clone(),
                actor.clone(),
                device.clone(),
                Then { yes: true },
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
            | ProposedAct::AuthCode { .. }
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

/// How long a one-press answer waits on the device, where Undo still works.
const HOLD: Duration = Duration::from_secs(5);
/// How long a mail to someone waits: nobody can take it back.
const HOLD_MAIL: Duration = Duration::from_secs(10);

/// How long the device keeps `answer` to `act` before it is spelled; nothing is kept for Fix.
#[must_use]
pub(crate) fn hold(act: &ProposedAct, answer: &Answering) -> Duration {
    match answer {
        Answering::Fix => Duration::ZERO,
        Answering::Dismiss { .. } | Answering::Drop { .. } => HOLD,
        Answering::Tap { .. } => match act {
            ProposedAct::Email { .. } | ProposedAct::Forward { .. } => HOLD_MAIL,
            ProposedAct::Device { .. }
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
            | ProposedAct::AuthCode { .. }
            | ProposedAct::CalendarEvent { .. }
            | ProposedAct::Connect { .. }
            | ProposedAct::Disconnect { .. }
            | ProposedAct::Grant { .. }
            | ProposedAct::Remember { .. }
            | ProposedAct::Consolidate { .. }
            | ProposedAct::Decision { .. } => HOLD,
        },
    }
}

fn millis(d: Duration) -> u32 {
    u32::try_from(d.as_millis()).unwrap_or(u32::MAX)
}

const fn tap(note: String, always: bool) -> Answering {
    Answering::Tap {
        note,
        always,
        endorsement: None,
    }
}

fn asked_line<M>(shown: &Pending) -> Option<Node<M>> {
    match shown {
        Pending::Quiet => None,
        Pending::Waiting => Some(crate::chrome::inline_wait()),
        Pending::Refused { e } => Some(view! { Span "problem" [e.as_str()] }),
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
                    view! { Dt [field_word(&c.field)] },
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
        t.pending_todo.then(|| para("proposedpending", "This todo is not added yet. Another card adds it, so tap that one first.")),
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

fn coding(
    s: &CodingSession,
    shown: &Pending,
    ui: &Ui,
    key: &Key,
    writes: bool,
    offsets: &[Offset],
) -> Node<Ev> {
    let (state, id, head): (&str, &str, String) = match s {
        CodingSession::Fired { id, at, .. } => {
            ("fired", id, format!("Running since {}", when(offsets, at)))
        }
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
        Pending::Waiting => vec![crate::chrome::inline_wait()],
        Pending::Refused { e } => vec![view! { Span "problem" [e.as_str()] }, idle()],
        Pending::Quiet
            if ui.step
                == (Step::Saying {
                    verb: "drop".to_owned(),
                }) =>
        {
            vec![
                reason(key, ui, "Why not? (done by hand, wrong task…)", Ev::Drop),
                button("act act-drop confirming", "Dismiss", Ev::Drop),
                button("act act-keep", "Keep", Ev::Close),
            ]
        }
        Pending::Quiet => vec![idle()],
    });
    view! { Section {Class => format!("codingsession codingsession-{state}"), Data("session") => id} [
        para("codinghead", head),
        body,
        controls.map(|c| view! { Div "proposalact-row" [c] }),
    ] }
}

fn reason(key: &Key, ui: &Ui, placeholder: &str, submit: Ev) -> Node<Ev> {
    form::compact(
        &key.field("reason"),
        "Why not?",
        placeholder,
        &ui.text,
        Ev::Typed,
        Some(submit),
    )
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

fn control(n: usize, a: &CardAnswer, key: &Key, entry: Entry) -> Node<Ev> {
    let class = format!("act act-{}", a.verb);
    match &a.asks {
        // The words stay in the field, and the page learns only whether there are any: the tap reads
        // them from the field. A text field masked by the stylesheet, so no password manager takes it
        // for a sign-in and offers to keep the value.
        Asks::Value { input } => view! { Div "proposalsecretfield" [
            components::field(
                &Field::new(key.field("secret"), input.as_str(), SECRET, "")
                    .prompt("Paste it here")
                    .said(match entry {
                        Entry::Refused => Said::Refused("Paste the value first.".to_owned()),
                        Entry::Empty | Entry::Filled => Said::Quiet,
                    }),
                move |heard| match heard {
                    Heard::Typed(Typed(words)) => Ev::Entered(Entry::of(&words)),
                    Heard::Enter => Ev::Yes(n),
                    Heard::Escape => Ev::Entered(entry),
                },
            ),
            view! { Button {Type => "button", Class => class} @click(Ev::Yes(n)) [a.label.as_str()] },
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
    entry: Entry,
    shown: &Pending,
    reply: Option<&Node<Ev>>,
) -> Vec<Node<Ev>> {
    let mut v: Vec<Node<Ev>> = asked_line(shown).into_iter().collect();
    v.extend(
        performing
            .iter()
            .enumerate()
            .filter(|(_, a)| !matches!(a.asks, Asks::Value { .. }))
            .map(|(n, a)| control(n, a, key, entry)),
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
    /// The device could not write the decision, and keeps it: said, with a way to let it go.
    Unmade,
    Confirming(usize, &'a CardAnswer),
    Saying,
    Idle,
}

fn acting<'a>(d: Drawn<'a>, ui: &Ui, shown: &Pending, stance: &Stance<'a>) -> Acting<'a> {
    let row = d.row;
    if !row.state.asks() || stance.took() {
        Acting::Settled
    } else if !matches!(d.reach, Reach::Writes) {
        Acting::Readonly
    } else if shown.waits() {
        Acting::Waiting
    } else if matches!(stance, Stance::Journal(CardStanding::Unmade {})) {
        Acting::Unmade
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
fn asked_value(d: Drawn<'_>, acting: &Acting<'_>, key: &Key, entry: Entry) -> Option<Node<Ev>> {
    let card = &d.row.card;
    let asking = matches!(acting, Acting::Idle) && card.problem.is_empty();
    (d.row.state.asks() && matches!(d.reach, Reach::Writes))
        .then(|| {
            card.answers
                .iter()
                .enumerate()
                .find(|(_, a)| matches!(a.asks, Asks::Value { .. }))
        })
        .flatten()
        .map(|(n, a)| view! { Div "proposalask" {Hidden => !asking} [control(n, a, key, entry)] })
}

fn acts(
    d: Drawn<'_>,
    acting: &Acting<'_>,
    ui: &Ui,
    key: &Key,
    entry: Entry,
    shown: &Pending,
    reply: Option<&Node<Ev>>,
) -> Option<Node<Ev>> {
    let row = d.row;
    let card = &row.card;
    let parts: Vec<Node<Ev>> = match acting {
        Acting::Settled => {
            return reply
                .is_some()
                .then(|| view! { Div "proposalact-row" [reply.cloned()] });
        }
        Acting::Readonly => return Some(readonly(d)),
        Acting::Waiting => {
            return Some(view! { Div "proposalact-row" [asked_line(shown), reply.cloned()] });
        }
        Acting::Unmade => {
            return Some(view! { Div "proposalact-row" [
                view! { Span "proposalunmade" ["Not sent yet: this phone could not write your answer. It is kept here and tried again, or you can let it go."] },
                button("act act-letgo", "Let it go", Ev::LetGo),
                reply.cloned(),
            ] });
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
                form::compact(
                    &key.field("note"),
                    "Why, or what next",
                    "Why, or what next",
                    &ui.text,
                    Ev::Typed,
                    Some(Ev::Yes(*n)),
                ),
            ]
        }
        Acting::Saying => vec![
            reason(
                key,
                ui,
                "Why not? (wrong person, already sent, not yet…)",
                Ev::Dismiss,
            ),
            button("act act-dismiss confirming", "Dismiss", Ev::Dismiss),
            button("act act-canceldismiss", "Keep", Ev::Close),
        ],
        Acting::Idle => {
            let performing: &[CardAnswer] = if card.problem.is_empty() {
                &card.answers
            } else {
                &[]
            };
            idle(performing, key, entry, shown, reply)
        }
    };
    Some(view! { Div {Class => "proposalact-row", Data("field") => key.field("act")} [parts] })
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
const TO_FIT: usize = 3;
/// How many copies the closed card names before it counts the rest.
const CC_FIT: usize = 2;

fn details(d: Drawn<'_>, key: &Key, open: Fold, carried: usize) -> Node<Ev> {
    let row = d.row;
    let card = &row.card;
    let id = format!("details-{}", key.print());
    view! { Div "proposaldetails" [Disclosure::new("Details", open, id).drawn("", Ev::Details(open.flip()), || vec![view! { Div "detailsbody" [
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
    ] }])] }
}

/// A card's parts in their places, each present or not.
type Parts = Vec<Option<Node<Ev>>>;

impl Pending {
    /// What the card says of the decision on it: the words of a refusal, or of an answer that was not kept.
    fn of(stance: &Stance<'_>) -> Pending {
        match stance {
            Stance::Journal(CardStanding::Refused { why }) => Pending::Refused {
                e: format!("Not taken by the box: {why}"),
            },
            Stance::Unkept(words) => Pending::Refused {
                e: (*words).to_owned(),
            },
            Stance::Undecided
            | Stance::Made
            | Stance::Journal(
                CardStanding::Held { .. }
                | CardStanding::Kept {}
                | CardStanding::Unmade {}
                | CardStanding::Sending {}
                | CardStanding::AwaitingTrust {}
                | CardStanding::Taken {},
            ) => Pending::Quiet,
        }
    }
}

/// The notice offered while an answer is held, so that it can be taken back.
fn held_notice(key: &Key, row: &ProposalRow, answer: &Answering, hold_ms: u32) -> Option<Out> {
    (hold_ms > 0).then(|| {
        let said = if matches!(
            (answer, &row.act),
            (
                Answering::Tap { .. },
                ProposedAct::Email { .. } | ProposedAct::Forward { .. }
            )
        ) {
            "Sending"
        } else {
            "Answered"
        };
        Out::Offer(
            format!("{said}: {}", row.card.title),
            key.clone(),
            u64::from(hold_ms),
        )
    })
}

/// What goes and what stays, under an erase card that is being asked.
fn erase_list(row: &ProposalRow, acting: &Acting, key: &Key, open: Fold) -> Option<Node<Ev>> {
    let asked = matches!(acting, Acting::Confirming(..));
    (asked && matches!(row.act, ProposedAct::Erase { .. })).then(|| {
        let id = format!("erasure-{}", key.print());
        erasure::fold(open, id, Ev::Erasure(open.flip()))
    })
}

fn view(
    d: Drawn<'_>,
    ui: &Ui,
    entry: Entry,
    key: &Key,
    stance: &Stance<'_>,
    open: Opened,
) -> (Vec<(viewtree::Attr, String)>, Parts) {
    let row = d.row;
    let card = &row.card;
    let shown = Pending::of(stance);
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
    let details = details(d, key, open.details, carried);
    let outcome =
        (row.state != ProposalState::Standing).then(|| para("proposaloutcome", said(row)));
    let acting = acting(d, ui, &shown, stance);
    let asked = asked_value(d, &acting, key, entry);
    let acts = acts(d, &acting, ui, key, entry, &shown, reply.as_ref());
    let erasure = erase_list(row, &acting, key, open.erasure);
    let session = (!row.state.asks())
        .then(|| {
            row.coding
                .as_ref()
                .map(|s| coding(s, &shown, ui, key, writes, d.offsets))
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
            CardLink::Fix { label, .. } => (writes && !stance.took()).then(|| {
                view! { Button "act act-fix proposallink" {Type => "button"} @click(Ev::Fix) [label.as_str()] }
            }),
        }),
        (!card.problem.is_empty()).then(|| {
            para(
                "problem proposalproblem",
                format!("This change no longer fits: {}", card.problem),
            )
        }),
        Some(details),
        outcome,
        session,
        asked,
        acts,
        erasure,
    ];
    (attrs, parts)
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Asking {
    Act {
        key: Key,
        then: Then,
    },
    Endorse {
        key: Key,
        then: Then,
        note: String,
        at: Asked,
    },
    LetGo {
        key: Key,
    },
}

viewtree::kinded!(Asking: Act, Endorse, LetGo);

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
                effects.push(Effect::Other(AppEffect::SetRegister { register, value }));
            }
            Out::Act(key, act, secret, then) => {
                effects.push(Effect::Other(AppEffect::Act {
                    ask: ask(Asking::Act { key, then }),
                    act,
                    secret,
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
            Out::Reveal(field) => effects.push(Effect::Scroll {
                to: viewtree::Scroll::Into { field },
            }),
            Out::Toast(kind, words) => effects.push(Effect::Toast { words, kind }),
            Out::Offer(words, key, lasts_ms) => {
                effects.push(Effect::Other(AppEffect::Undoable {
                    words,
                    lasts_ms,
                    ask: ask(Asking::LetGo { key }),
                }));
            }
            Out::Go(href) => effects.push(Effect::Go { href }),
        }
    }
    (effects, replies)
}

impl Cards {
    /// A fix whose card already moved goes on at once.
    pub(crate) fn asked<'a>(
        &mut self,
        asking: Asking,
        a: Answer,
        row: impl Fn(&Key) -> Option<&'a ProposalRow>,
    ) -> Vec<Out> {
        match asking {
            Asking::Act { key, .. } => {
                let mut out = self.answered(&key, a, &row);
                out.extend(self.settled(row));
                out
            }
            Asking::Endorse {
                key,
                then,
                note,
                at,
            } => self.endorsed(&key, (at, note, then), a),
            Asking::LetGo { key } => pressed(&a)
                .then(|| row(&key))
                .flatten()
                .map(|row| {
                    let at = asked(&key, row);
                    vec![Out::Act(
                        key.clone(),
                        Act::LetGo { at },
                        Secret::None,
                        Then { yes: false },
                    )]
                })
                .unwrap_or_default(),
        }
    }

    /// The cards this tab said yes to whose try has not ended: the row is as it was at the tap, or
    /// the box is at it, as with a sign-in waiting for its provider. A page counts these among its
    /// unanswered writes, so the reading that ends one is drawn at once.
    pub(crate) fn unended<'a>(
        &self,
        row: impl Fn(&Key) -> Option<&'a ProposalRow>,
    ) -> impl Iterator<Item = ObjectKey> {
        self.said_yes
            .iter()
            .filter_map(move |(key, &(tries, stood))| {
                let r = row(key)?;
                let untried = r.tries == tries && r.state == stood;
                let at_it = r.tries == tries + 1 && r.state == ProposalState::Started;
                (untried || at_it).then(|| ObjectKey(key.reference()))
            })
    }

    /// The cards this tab said yes to.
    pub(crate) fn tapped(&self) -> impl Iterator<Item = &Key> {
        self.said_yes.keys()
    }

    /// Taps the link's card again with the link it was last tapped with.
    #[must_use]
    pub(crate) fn resend(link: &Key, row: &ProposalRow) -> Out {
        Out::Act(
            link.clone(),
            Act::Answer {
                at: asked(link, row),
                answer: tap(String::new(), false),
                hold_ms: 0,
            },
            Secret::Kept { kept: link.print() },
            Then { yes: false },
        )
    }
}

#[must_use]
pub(crate) fn taken(a: &Answer) -> bool {
    answered::<Kept>(a.clone()).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;
    use viewtree::Text;

    /// A card's state is kept on the device, so a copy that an older build kept must still read.
    #[test]
    fn a_kept_card_state_reads_as_it_was_kept() {
        let kept = |v: serde_json::Value| opaque::typed::<Ui>(&v);
        let saying = kept(json!({"step": {"type": "Saying", "verb": "drop"}, "text": "no"}));
        assert_eq!(
            saying.expect("a state kept before"),
            Ui {
                step: Step::Saying {
                    verb: "drop".to_owned()
                },
                text: "no".to_owned(),
            }
        );
        assert!(kept(json!({"step": {"type": "Idle"}, "text": ""})).is_ok());
        assert!(kept(json!({"step": "Idle"})).is_err());
    }

    /// A row of the sign-in card at `state`, with `outcome`.
    fn row(state: &str, outcome: &str) -> ProposalRow {
        serde_json::from_value(serde_json::json!({
            "index": 0, "proposal": "p0", "decided": {"kind": "undecided"},
            "act": {"kind": "auth", "account": "ada@example.test", "sentence": "Sign in."},
            "why": "Because", "sources": ["todo:life/renewcard"], "at": "2026-11-13T09:00:00",
            "state": state, "outcome": outcome, "tries": 0, "turn": 1, "coding": null,
            "announced": null, "revises": null,
            "card": {"title": "Sign in", "by": {"kind": "setup"}, "sentence": "Sign in.",
                "fields": [], "body": "", "rows": [], "files": [], "problem": "",
                "answers": [], "uncertain": "", "failed": "Not done",
                "readonly": "", "link": null, "reaches": {"kind": "nobody"}}
        }))
        .expect("a row")
    }

    /// A fix is kept before the box performs it, and the place it goes on to is served only once it
    /// has: the page goes on once, when its card has moved, and never for a fix the device did not
    /// keep.
    #[test]
    fn a_fix_goes_on_once_its_card_has_moved() {
        let key = Key {
            conversation: "setup".to_owned(),
            index: 0,
        };
        let standing = row("standing", "");
        let started = row("started", "started at 09:00, open until 09:30");
        let tapped = || {
            let mut cards = Cards::default();
            cards.following.insert(
                key.clone(),
                Follow {
                    was: signature(&standing),
                    go: "#/conversation/setup".to_owned(),
                },
            );
            cards
        };
        let gone = vec![Out::Go("#/conversation/setup".to_owned())];
        let kept = Answer::Done {
            body: Text::printed(&serde_json::json!({})),
        };

        let mut cards = tapped();
        assert!(
            cards.answered(&key, kept, |_| Some(&standing)).is_empty(),
            "kept is not performed"
        );
        assert!(cards.settled(|_| Some(&standing)).is_empty());
        assert_eq!(cards.settled(|_| Some(&started)), gone);
        assert!(cards.settled(|_| Some(&started)).is_empty(), "said once");

        let mut refused = tapped();
        let words = Answer::Refused {
            status: 403,
            words: "this device only reads".to_owned(),
        };
        assert!(
            refused
                .answered(&key, words, |_| Some(&standing))
                .is_empty()
        );
        assert_eq!(
            refused.made.get(&key),
            Some(&Made::Unkept("this device only reads".to_owned())),
            "the card says it did not keep the answer"
        );
        assert!(
            refused.settled(|_| Some(&started)).is_empty(),
            "a fix not kept goes nowhere"
        );
    }

    fn decided() -> impl Strategy<Value = Decided> {
        let words = || prop::sample::select(vec!["a", "the box said no"]).prop_map(str::to_owned);
        let standing = prop_oneof![
            (1..1000i64).prop_map(|until| CardStanding::Held { until }),
            Just(CardStanding::Kept {}),
            Just(CardStanding::Unmade {}),
            Just(CardStanding::Sending {}),
            Just(CardStanding::AwaitingTrust {}),
            words().prop_map(|why| CardStanding::Refused { why }),
            Just(CardStanding::Taken {}),
        ];
        prop_oneof![
            Just(Decided::Undecided {}),
            standing.prop_map(|standing| Decided::Decided { standing }),
        ]
    }

    /// What a card of `row` draws, from a page that remembers `made` of its answer.
    fn drawn_with(row: &ProposalRow, made: Option<&Made>) -> String {
        let mut cards = Cards::default();
        let key = Key::of("setup", row);
        if let Some(made) = made {
            cards.made.insert(key, made.clone());
        }
        let names = crate::named::Known::default();
        let drawn = Drawn {
            conversation: "setup",
            row,
            placed: Placed::Conversation,
            reach: &Reach::Writes,
            offsets: &[],
            names: names.names(None),
            opened: false,
        };
        format!("{:?}", cards.view(drawn, None, Vec::new(), |_, ev| ev))
    }

    proptest::proptest! {
        /// A card offers what its row and the standing of the decision on it say. What the page
        /// remembers of an answer shows only until the row has a standing of its own.
        #[test]
        fn a_card_is_a_function_of_its_row_and_standing(
            decided in decided(),
            made in prop::option::of(prop_oneof![
                Just(Made::Kept),
                Just(Made::Unkept("not kept".to_owned())),
            ]),
        ) {
            let mut row = row("standing", "");
            row.decided = decided.clone();
            let key = Key::of("setup", &row);
            let mut cards = Cards::default();
            if let Some(made) = &made {
                cards.made.insert(key.clone(), made.clone());
            }
            let stance = cards.stance(&key, &row);
            let tree = drawn_with(&row, made.as_ref());
            if matches!(decided, Decided::Decided { .. }) {
                prop_assert_eq!(&tree, &drawn_with(&row, None), "the row's standing shadows the page's memory");
            }
            let (dismiss, let_go) = (tree.contains("act-dismiss"), tree.contains("act-letgo"));
            match stance {
                Stance::Journal(CardStanding::Unmade {}) => prop_assert!(let_go && !dismiss),
                s if s.took() => prop_assert!(!let_go && !dismiss),
                _ => prop_assert!(dismiss && !let_go),
            }
        }
    }
}
