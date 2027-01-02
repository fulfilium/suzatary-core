//! A proposal card, drawn the same in a conversation, the Inbox and Settings. Its text is set as
//! text, a yes is confirmed by a second press, and a tap carries an index, never a body.

use crate::part::Tag;
use chrono::Datelike;
use prosopon::ToastKind;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

use prodrome_json::FromJson;
use serde::Serialize;
use suzatary_base::opaque::{self, Opaque};
use suzatary_base::reference::Reference;
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::tap_answer::TapAnswer;
use suzatary_inbox::wire::inbox::{
    Asker, Asks, CardAnswer, CardFile, CardLink, CodingFile, CodingSession, FileFrom, FixThen,
    ProposedAct, ProposedObject, Reaches, Subject,
};
use suzatary_topics::wire::topics::{ProposalRow, ProposalState};
use viewtree::Attr::{Class, Data, Hidden, Href, Title, Type};
use viewtree::node::slot;
use viewtree::state::ObjectKey;
use viewtree::{Node, Sealed, view};

use crate::chrome::{Chips, link, para, prose};
use crate::digest;
use crate::erasure;
use crate::form::{self, SECRET};

use crate::named::Names;
use crate::over::{self, Lies};
use crate::pending::Pending;
use crate::places::Place;
use crate::runtime::{AppEffect, AskedCard, Local, Proof, Reach, Register, Secret, Untrusted};
use crate::settings::Section;
use crate::shared::{Draft, Goes, Shared, Stance, Unmade};
use crate::todoparts::field_word;
use crate::zone::{self, Offset, when};
use components::{Disclosure, Field, Fold, Folds, Heard, Said, Typed};
use prosopon::{answered, read};
use viewtree::Answer;
use viewtree::kit::Reading;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, ts_rs::TS)]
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
    /// The card under its line.
    Line(Key),
    /// A card whose run is open.
    Run(Key),
}

impl fmt::Display for CardFold {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CardFold::Details(key) => write!(f, "details:{}", key.print()),
            CardFold::Erasure(key) => write!(f, "erasure:{}", key.print()),
            CardFold::Line(key) => write!(f, "line:{}", key.print()),
            CardFold::Run(key) => write!(f, "run:{}", key.print()),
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
            "line" => Ok(CardFold::Line(key)),
            "run" => Ok(CardFold::Run(key)),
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
    /// The card's line takes this fold.
    Line(Fold),
    /// The run of these cards takes this fold.
    Run(Fold, Vec<u32>),
    Yes(usize),
    Dismiss,
    Drop,
    Reply,
    Fix,
    /// Takes the answer back while it is held.
    LetGo,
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
    Seal(AskedCard, Proof),
    /// Asks for the instant of the answer to this card.
    Clock(Key, ProposalId),
    Reply(Key),
    Focus(String),
    /// Brings the element marked `data-field` into the middle of the window.
    Reveal(String),
    Toast(ToastKind, String),
    Go(String),
}

impl Out {
    /// The card whose typed value this asks the tab to keep.
    pub(crate) fn kept(&self) -> Option<&Key> {
        match self {
            Self::Seal(
                at,
                Proof::Value {
                    secret: Secret::Field { keep: Some(_), .. },
                },
            ) => Some(&at.key),
            Self::Seal(..)
            | Self::Clock(..)
            | Self::Keep(..)
            | Self::Reply(_)
            | Self::Focus(_)
            | Self::Reveal(_)
            | Self::Toast(..)
            | Self::Go(_) => None,
        }
    }
}

/// How this tab tapped a card: a yes, with its row's `tries` and state at the tap, or a Fix, which
/// ends no try of it.
#[derive(Debug, Clone, Copy)]
enum Awaits {
    Yes { tries: u32, stood: ProposalState },
    Fix,
}

/// More cards than this naming one card are not told apart.
const NAMING: usize = 8;

#[derive(Debug, Clone, Default)]
pub(crate) struct Cards {
    uis: BTreeMap<Key, Ui>,
    /// What the page knows of the words in a secret's field, and never the words: the tap reads them from the field.
    /// `Refused` is an empty field that a tap met, until something is typed. Kept in memory only.
    entries: BTreeMap<Key, Entry>,
    /// The details and lines the viewer opened or shut.
    details: Folds<CardFold, 256>,
    /// The cards of the runs the viewer opened, every one of them: older messages can split a run, and both halves
    /// stay open. A set and not a fold each, since one run can hold more cards than `details` has room for.
    runs: BTreeSet<Key>,
    /// Cards this page has held while they were whole: one that ends meanwhile stays as it is.
    whole: BTreeSet<Key>,
    /// Fixes the page sent: each goes on once its card has moved, since the place it goes on to is
    /// served only once the box has performed it.
    following: BTreeMap<Key, Follow>,
    /// The cards this tab tapped to have something done. A tap the device did not keep is taken
    /// out again.
    said_yes: BTreeMap<Key, Awaits>,
    shared: Shared,
}

/// A fix, with the card's signature when it was tapped.
#[derive(Debug, Clone)]
struct Follow {
    was: String,
    go: String,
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

/// A card whose change the box refused, while the secretary has it.
const REFUSED: &str =
    "This did not go through. The secretary will write it again, or tell you what you can do.";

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
        ProposalState::Failed => {
            format!("{}, {}: {o}", p.card.failed, tried(p.tries))
        }
        ProposalState::Refused => REFUSED.to_owned(),
        ProposalState::Fault | ProposalState::Told => o.clone(),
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
    /// Under the card's line in a conversation, which says the title and how it ended.
    Lined,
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

    /// The cards' open folds, as the restore shelf names them.
    pub(crate) fn open_names(&self) -> Vec<String> {
        let mut names = self.details.open_names();
        names.extend(
            self.runs
                .iter()
                .map(|k| CardFold::Run(k.clone()).to_string()),
        );
        names
    }

    /// Opens the folds that `names` print.
    pub(crate) fn open_named(&mut self, names: &[String]) {
        self.runs.clear();
        let mut folds = Vec::new();
        for name in names {
            match name.parse() {
                Ok(CardFold::Run(key)) => {
                    self.runs.insert(key);
                }
                Ok(CardFold::Details(_) | CardFold::Erasure(_) | CardFold::Line(_)) | Err(()) => {
                    folds.push(name);
                }
            }
        }
        self.details.open_named(folds).ok();
    }

    fn entry(&self, key: &Key) -> Entry {
        self.entries.get(key).copied().unwrap_or_default()
    }

    fn ui(&self, key: &Key) -> Ui {
        self.uis.get(key).cloned().unwrap_or_default()
    }

    /// A fix goes on once its card moves.
    pub(crate) fn settled<'a>(
        &mut self,
        row: impl Fn(&Key) -> Option<&'a ProposalRow>,
    ) -> Vec<Out> {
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

    /// The device's copy of the Inbox, and each card's own register, read while the card is drawn and
    /// not once it goes.
    pub(crate) fn listening<'a, H, A, S>(
        &'a self,
        rows: impl IntoIterator<Item = (&'a str, &'a ProposalRow)> + 'a,
        hold: fn(Held) -> H,
        ask: fn(Asking) -> A,
    ) -> impl Iterator<Item = crate::runtime::Listens<H, A, S>> + 'a
    where
        H: 'a,
        A: 'a,
        S: 'a,
    {
        let registers = rows.into_iter().map(move |(conversation, row)| {
            let key = Key::of(conversation, row);
            let register = key.register();
            prosopon::watch(hold(Held::Register(key)), register)
        });
        let rest = self
            .shared
            .comes()
            .then(|| prosopon::frames(ask(Asking::Rest)));
        std::iter::once(prosopon::watch(hold(Held::Opening), Local::Inbox))
            .chain(rest)
            .chain(registers)
    }

    pub(crate) fn held(&mut self, held: Held, reading: Reading<Answer>) {
        match held {
            Held::Register(key) => {
                if let Reading::Val { v } = read::<Opaque>(reading) {
                    self.uis
                        .insert(key, opaque::typed::<Ui>(&v.0).unwrap_or_default());
                }
            }
            Held::Opening => match read(reading) {
                Reading::Loading => {}
                Reading::Error { e } => self.shared.unread(e),
                Reading::Val { v } => self.shared.opened(v),
            },
        }
    }

    pub(crate) const fn shared(&self) -> &Shared {
        &self.shared
    }

    pub(crate) const fn shared_mut(&mut self) -> &mut Shared {
        &mut self.shared
    }

    /// Begins the person's answer to a card, and gives what the page asks the host for to finish it.
    fn give(&mut self, key: &Key, row: &ProposalRow, giving: Giving, goes: Goes) -> Out {
        let draft = Draft {
            proposal: row.proposal.clone(),
            over: row.over.clone(),
            goes,
        };
        match giving {
            Giving::Plain(answer) => {
                self.shared.tapped(draft, answer);
                Out::Clock(key.clone(), row.proposal.clone())
            }
            Giving::Sealed { note, seal } => {
                self.shared.seals(draft, note);
                Out::Seal(
                    AskedCard {
                        key: key.clone(),
                        proposal: row.proposal.clone(),
                    },
                    seal,
                )
            }
        }
    }

    /// An answer that could not be made has nothing to go on to.
    fn unmade(&mut self, key: &Key) {
        self.following.remove(key);
        self.said_yes.remove(key);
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
                self.fold(CardFold::Details(key.clone()), *to);
                return Vec::new();
            }
            Ev::Erasure(to) => {
                self.fold(CardFold::Erasure(key.clone()), *to);
                return Vec::new();
            }
            Ev::Line(to) => {
                self.fold(CardFold::Line(key.clone()), *to);
                return Vec::new();
            }
            Ev::Run(to, cards) => {
                let cards = cards.iter().map(|&index| Key {
                    index,
                    ..key.clone()
                });
                match to {
                    Fold::Open => self.runs.extend(cards),
                    Fold::Shut => cards.for_each(|card| {
                        self.runs.remove(&card);
                    }),
                }
                return Vec::new();
            }
            Ev::Open(Step::Confirming { .. }) => {
                self.fold(CardFold::Details(key.clone()), Fold::Open);
                self.fold(CardFold::Erasure(key.clone()), Fold::Shut);
            }
            Ev::Entered(entry) => {
                self.entries.insert(key.clone(), *entry);
                return Vec::new();
            }
            Ev::LetGo => {
                self.shared.take_back(&row.proposal);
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
            Wants::Answer(giving, go) => {
                self.entries.remove(key);
                let awaits = match &giving {
                    Giving::Plain(TapAnswer::Perform { .. }) | Giving::Sealed { .. } => {
                        Some(Awaits::Yes {
                            tries: row.tries,
                            stood: row.state,
                        })
                    }
                    Giving::Plain(TapAnswer::Fix) => Some(Awaits::Fix),
                    Giving::Plain(
                        TapAnswer::Dismiss { .. }
                        | TapAnswer::Drop { .. }
                        | TapAnswer::Check
                        | TapAnswer::Value { .. }
                        | TapAnswer::Endorse { .. },
                    ) => None,
                };
                if let Some(awaits) = awaits {
                    self.said_yes.insert(key.clone(), awaits);
                }
                if let Some(go) = go {
                    let was = signature(row);
                    self.following.insert(key.clone(), Follow { was, go });
                }
                let goes = goes(row, &giving);
                (rest, vec![self.give(key, row, giving, goes)])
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

    /// A shut fold reads as one never set, so a page that holds all it can forgets the shut ones first.
    fn fold(&mut self, name: CardFold, to: Fold) {
        if self.details.set(name.clone(), to).is_err() {
            let folds = self.details.set_ones().into_iter();
            let open = folds.filter(|(_, fold)| *fold == Fold::Open);
            self.details.follow(open.map(|(name, _)| name));
            self.details.set(name, to).ok();
        }
    }

    /// Opens the line of each card drawn after turn `turn`, as a link to that turn asks: its run, and the card itself
    /// where it is the only one.
    pub(crate) fn linked(&mut self, conversation: &str, rows: &[ProposalRow], turn: usize) {
        let keys: Vec<Key> = (rows.iter())
            .filter(|r| r.turn == turn.saturating_add(1))
            .map(|r| Key::of(conversation, r))
            .collect();
        if let [one] = keys.as_slice() {
            self.fold(CardFold::Line(one.clone()), Fold::Open);
        }
        self.runs.extend(keys);
    }

    /// Notes which of `rows`, drawn now, are whole.
    pub(crate) fn looked_at<'a>(
        &mut self,
        conversation: &str,
        rows: impl IntoIterator<Item = &'a ProposalRow>,
    ) {
        let whole = rows.into_iter().filter(|r| over::lies(r) == Lies::Whole);
        self.whole.extend(whole.map(|r| Key::of(conversation, r)));
    }

    /// How the card stands on this page.
    pub(crate) fn lies(&self, conversation: &str, row: &ProposalRow) -> Lies {
        if self.whole.contains(&Key::of(conversation, row)) {
            Lies::Whole
        } else {
            over::lies(row)
        }
    }

    /// A card that is over, as one line that opens to the card.
    #[must_use]
    pub(crate) fn line<M: 'static>(&self, d: Drawn<'_>, lift: fn(Key, Ev) -> M) -> Node<M> {
        let key = Key::of(d.conversation, d.row);
        let fold = self.details.of(&CardFold::Line(key.clone()), Fold::Shut);
        let id = format!("line-{}", key.print());
        let opening = Disclosure::new(what(d.row), fold, id);
        let under = Drawn {
            placed: Placed::Lined,
            ..d
        };
        let line = components::unfolds(opening)
            .fact("how", said(d.row).as_str())
            .draw(lift(key, Ev::Line(fold.flip())), || {
                vec![self.view(under, Vec::new(), lift)]
            });
        view! { Div "cardline" [line] }
    }

    /// One line for `rows`, which were all taken back, over their own `lines`. It is open while any of them is in
    /// a run the viewer opened, so cards that join it later leave it as it is.
    #[must_use]
    pub(crate) fn run<M: 'static>(
        &self,
        conversation: &str,
        rows: &[&ProposalRow],
        offsets: &[Offset],
        lines: Vec<(String, Node<M>)>,
        lift: fn(Key, Ev) -> M,
    ) -> Option<(String, Node<M>)> {
        let key = Key::of(conversation, rows.last()?);
        let open = (rows.iter()).any(|r| self.runs.contains(&Key::of(conversation, r)));
        let fold = Fold::of_open(open);
        let cards = rows
            .iter()
            .map(|r| Key::of(conversation, r).index)
            .collect();
        let days = (rows.iter())
            .filter_map(|r| zone::ms(&r.at))
            .map(|ms| zone::day_ms(offsets, ms));
        let count = rows.len();
        let label = match (days.clone().min(), days.max()) {
            (Some(first), Some(last)) if first != last => {
                let short = if first.year() == last.year() {
                    "%-d\u{a0}%b"
                } else {
                    "%-d\u{a0}%b\u{a0}%Y"
                };
                let (first, last) = (first.format(short), last.format(short));
                format!("{count} cards taken back, {first} to {last}")
            }
            (Some(day), _) => format!("{count} cards taken back on {}", day.format("%-d\u{a0}%b")),
            (None, _) => format!("{count} cards taken back"),
        };
        let named = format!("r{}", key.index);
        let id = format!("run-{}", key.print());
        let node = Disclosure::new(label, fold, id).drawn(
            "cardrun",
            lift(key, Ev::Run(fold.flip(), cards)),
            || vec![components::rows(lines).into()],
        );
        Some((named, node))
    }

    /// `within` stands inside it, after its own parts.
    #[must_use]
    pub(crate) fn view<M: 'static>(
        &self,
        d: Drawn<'_>,
        within: Vec<Node<M>>,
        lift: fn(Key, Ev) -> M,
    ) -> Node<M> {
        let key = Key::of(d.conversation, d.row);
        let (attrs, parts) = view(
            d,
            &self.ui(&key),
            self.entry(&key),
            &key,
            self.shared.stance(d.row),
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
        el.child(mapped).child(within).node()
    }
}

enum Wants {
    Ui(Ui),
    Out(Vec<Out>),
    /// An answer, and where the page goes on to once its card has moved.
    Answer(Giving, Option<String>),
}

/// The person's answer, as far as the page can make it.
enum Giving {
    Plain(TapAnswer),
    /// The host seals its value or signs the device it trusts.
    Sealed {
        note: String,
        seal: Proof,
    },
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
    let reason = |answer: fn(String) -> TapAnswer| {
        let r = note();
        if r.is_empty() {
            Wants::Out(vec![
                Out::Focus(key.field("reason")),
                Out::Toast(ToastKind::Error, WHY_FIRST.to_owned()),
            ])
        } else {
            Wants::Answer(Giving::Plain(answer(r)), None)
        }
    };
    match ev {
        Ev::Open(step) => Wants::Ui(Ui {
            step,
            text: String::new(),
        }),
        Ev::Typed(text) => Wants::Ui(Ui { text, ..ui.clone() }),
        Ev::Close => Wants::Ui(Ui::default()),
        Ev::Details(_)
        | Ev::Erasure(_)
        | Ev::Line(_)
        | Ev::Run(..)
        | Ev::Entered(_)
        | Ev::LetGo => Wants::Ui(ui.clone()),
        Ev::Yes(n) => match performing.get(n) {
            Some(a) => yes(key, row, a, ui, value),
            None => Wants::Ui(ui.clone()),
        },
        Ev::Dismiss => reason(|reason| TapAnswer::Dismiss { reason }),
        Ev::Drop => reason(|reason| TapAnswer::Drop { reason }),
        Ev::Reply => Wants::Out(vec![Out::Reply(key.clone())]),
        Ev::Fix => match &row.card.link {
            Some(CardLink::Fix { then, .. }) => Wants::Answer(
                Giving::Plain(TapAnswer::Fix),
                match then {
                    FixThen::Place { href } => Some(href.clone()),
                },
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
        Asks::Now => Wants::Answer(perform(String::new(), false), None),
        Asks::Value { .. } => Wants::Answer(
            Giving::Sealed {
                note: String::new(),
                seal: Proof::Value {
                    secret: Secret::Field {
                        field: key.field("secret"),
                        keep: match value {
                            Value::Once => None,
                            Value::Again => Some(key.print()),
                        },
                    },
                },
            },
            None,
        ),
        Asks::Confirm { .. } => Wants::Answer(perform(note, false), None),
        Asks::Always { .. } => Wants::Answer(perform(note, true), None),
        Asks::Endorse { .. } => match &row.act {
            ProposedAct::Device { actor, key: device, .. } => Wants::Answer(
                Giving::Sealed {
                    note,
                    seal: Proof::Vouch {
                        writes_as: actor.clone(),
                        key: device.clone(),
                    },
                },
                None,
            ),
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
const HOLD: u32 = 5_000;
/// How long a mail to someone waits: nobody can take it back.
const HOLD_MAIL: u32 = 10_000;

/// How long the device keeps an answer to a card before it goes out, and what the notice says meanwhile.
fn goes(row: &ProposalRow, giving: &Giving) -> Goes {
    let held = |said: &str, ms| Goes::Held {
        words: format!("{said}: {}", row.card.title),
        ms,
    };
    match giving {
        Giving::Plain(TapAnswer::Fix) => Goes::AtOnce,
        Giving::Sealed { .. }
        | Giving::Plain(
            TapAnswer::Dismiss { .. }
            | TapAnswer::Drop { .. }
            | TapAnswer::Check
            | TapAnswer::Value { .. }
            | TapAnswer::Endorse { .. },
        ) => held("Answered", HOLD),
        Giving::Plain(TapAnswer::Perform { .. }) => match &row.act {
            ProposedAct::Email { .. } | ProposedAct::Forward { .. } => held("Sending", HOLD_MAIL),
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
            | ProposedAct::Decision { .. } => held("Answered", HOLD),
        },
    }
}

const fn perform(note: String, always: bool) -> Giving {
    Giving::Plain(TapAnswer::Perform { note, always })
}

fn asked_line<M: Clone + 'static>(shown: &Pending) -> Option<Node<M>> {
    match shown {
        Pending::Quiet => None,
        Pending::Waiting => Some(components::button_waiting("Waiting…")),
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
        Ok(r) => crate::named::mention(&r, names),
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
        Pending::Waiting => vec![components::button_waiting("Waiting…")],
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
        None,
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
    Confirming(usize, &'a CardAnswer),
    Saying,
    Idle,
}

fn acting<'a>(d: Drawn<'a>, ui: &Ui, shown: &Pending, stance: Stance<'_>) -> Acting<'a> {
    let row = d.row;
    if !row.state.asks() || stance.took() {
        Acting::Settled
    } else if !matches!(d.reach, Reach::Writes) {
        Acting::Readonly
    } else if shown.waits() {
        Acting::Waiting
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
                    None,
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

/// How a mail's line starts, and what it is about.
fn heading(subject: &Subject) -> (&'static str, &str) {
    let (lead, subject) = match subject {
        Subject::New { subject } => ("To", subject),
        Subject::Reply { thread } => ("Reply to", thread),
        Subject::Forward { subject } => ("Forward to", subject),
    };
    if subject.trim().is_empty() {
        (lead, NO_SUBJECT)
    } else {
        (lead, subject)
    }
}

/// What a card was, in the words it has for it. A card's title names only its kind.
fn what(row: &ProposalRow) -> String {
    let card = &row.card;
    if !card.sentence.is_empty() {
        return card.sentence.clone();
    }
    match &card.reaches {
        Reaches::Mail { to, subject, .. } => {
            let (lead, subject) = heading(subject);
            format!("{lead} {}: {subject}", named(to, TO_FIT))
        }
        Reaches::Nobody {} if card.rows.is_empty() => row.why.clone(),
        Reaches::Nobody {} => {
            let acts: Vec<String> = card.rows.iter().map(digest::sentence).collect();
            acts.join(", ")
        }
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
            let (lead, subject) = heading(subject);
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
    /// What the card says of the answer to it.
    fn of(stance: Stance<'_>) -> Pending {
        match stance {
            Stance::Waits => Pending::Waiting,
            Stance::Refused(why) => Pending::Refused {
                e: format!("Not taken by the box: {why}"),
            },
            Stance::Unkept(words) => Pending::Refused {
                e: words.to_owned(),
            },
            Stance::Undecided | Stance::Held { .. } | Stance::Going => Pending::Quiet,
        }
    }
}

/// What goes and what stays, under an erase card that is being asked.
fn erase_list(row: &ProposalRow, acting: &Acting, key: &Key, open: Fold) -> Option<Node<Ev>> {
    let asked = matches!(acting, Acting::Confirming(..));
    (asked && matches!(row.act, ProposedAct::Erase { .. })).then(|| {
        let id = format!("erasure-{}", key.print());
        erasure::fold(open, id, Ev::Erasure(open.flip()))
    })
}

/// What stands over the card: its kind and who asked. Under a line the line has said the kind.
fn heading_of(d: Drawn<'_>) -> Option<Node<Ev>> {
    let tag = match d.placed {
        Placed::Setup => None,
        Placed::Conversation | Placed::Lined | Placed::Inbox(_) | Placed::Settings => {
            asker_tag(&d.row.card.by)
        }
    };
    let context = match d.placed {
        Placed::Inbox(title) => Some(link(
            "proposalfrom",
            Place::conversation(d.conversation),
            title,
        )),
        Placed::Conversation | Placed::Lined | Placed::Setup | Placed::Settings => None,
    };
    let lined = matches!(d.placed, Placed::Lined);
    (!lined || tag.is_some()).then(|| {
        view! { Div "proposalhead" [
            (!lined).then(|| view! { Span "proposalact" [d.row.card.title.as_str()] }),
            tag.map(|(text, tip)| view! { Span "proposaltag" {Title => tip} [text] }),
            context,
        ] }
    })
}

fn class(d: Drawn<'_>, lies: Lies) -> String {
    let mut class = format!(
        "proposal proposal-{} proposal-act-{}",
        word(&d.row.state),
        tag_of(&d.row.act, "kind")
    );
    match lies {
        Lies::Whole => {}
        Lies::Over | Lies::TakenBack => class.push_str(" proposal-over"),
    }
    if d.opened {
        class.push_str(" opened");
    }
    class
}

fn view(
    d: Drawn<'_>,
    ui: &Ui,
    entry: Entry,
    key: &Key,
    stance: Stance<'_>,
    open: Opened,
) -> (Vec<(viewtree::Attr, String)>, Parts) {
    let row = d.row;
    let card = &row.card;
    let shown = Pending::of(stance);
    let writes = matches!(d.reach, Reach::Writes);
    let lies = over::lies(row);
    let reply = match d.placed {
        // A card that was taken back holds nothing to answer.
        Placed::Conversation | Placed::Lined | Placed::Inbox(_) | Placed::Setup => {
            (lies != Lies::TakenBack).then(|| button("act act-replyto", "Reply", Ev::Reply))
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
    let outcome = (row.state != ProposalState::Standing && !matches!(d.placed, Placed::Lined))
        .then(|| para("proposaloutcome", said(row)));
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
    let attrs = vec![
        (Class, class(d, lies)),
        (Data("field"), key.field("card")),
        (Data("proposal"), row.index.to_string()),
        (Data("conversation"), d.conversation.to_owned()),
        (Data("key"), key.print()),
    ];
    let parts: Vec<Option<Node<Ev>>> = vec![
        heading_of(d),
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
    Sealed {
        key: Key,
        proposal: ProposalId,
    },
    Moment {
        key: Key,
        proposal: ProposalId,
    },
    /// Another step, for the rest of the device's copy of the Inbox.
    Rest,
}

viewtree::kinded!(Asking: Sealed, Moment, Rest);

/// What a page with cards holds for them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Held {
    /// Where the person stands with one card.
    Register(Key),
    /// The device's copy of the Inbox.
    Opening,
}

viewtree::kinded!(Held: Register, Opening);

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
            Out::Seal(at, seal) => {
                let (key, proposal) = (at.key.clone(), at.proposal.clone());
                effects.push(Effect::Other(AppEffect::Seal {
                    ask: ask(Asking::Sealed { key, proposal }),
                    at,
                    seal,
                }));
            }
            Out::Clock(key, proposal) => effects.push(Effect::Other(AppEffect::Now {
                ask: ask(Asking::Moment { key, proposal }),
            })),
            Out::Reply(key) => replies.push(key),
            Out::Focus(field) => effects.push(Effect::Focus { field }),
            Out::Reveal(field) => effects.push(Effect::Scroll {
                to: viewtree::Scroll::Into { field },
            }),
            Out::Toast(kind, words) => effects.push(Effect::Toast { words, kind }),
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
            Asking::Sealed { key, proposal } => {
                if let Err(Unmade) = self.shared.sealed(&proposal, answered(a)) {
                    self.unmade(&key);
                    return Vec::new();
                }
                vec![Out::Clock(key, proposal)]
            }
            Asking::Moment { key, proposal } => {
                match answered::<u64>(a) {
                    Ok(at) => self.shared.at(&proposal, at),
                    Err(words) => {
                        self.shared.failed(&proposal, words);
                        self.unmade(&key);
                    }
                }
                self.settled(row)
            }
            Asking::Rest => {
                self.shared.more();
                Vec::new()
            }
        }
    }

    /// The writes of the cards this tab said yes to, as a page says them. It still waits on a card
    /// while the row is as it was at the tap or the box is at it, on the tap itself until the
    /// page's own Inbox has heard what became of it, and on one more card among those `drawn`
    /// naming a tapped card, as a card its tap made does. A reading that ends one rewrites the rows
    /// the page draws at once; a row it brings waits where it would move what is in view.
    /// A tap the box says no to, and a try the box ends without the whole act, refuses the write,
    /// so that reading is shown whole. A tap this device could not make is waited on no more
    /// (`unmade`).
    pub(crate) fn sealed<'a>(
        &self,
        row: impl Fn(&Key) -> Option<&'a ProposalRow>,
        drawn: impl IntoIterator<Item = &'a ProposalRow>,
    ) -> Sealed {
        let drawn: Vec<&'a ProposalRow> = drawn.into_iter().collect();
        let refused = self.said_yes.iter().filter_map(|(key, awaits)| {
            let Awaits::Yes { tries, .. } = *awaits else {
                return None;
            };
            let r = row(key)?;
            let ended = matches!(
                r.state,
                ProposalState::Failed
                    | ProposalState::Refused
                    | ProposalState::Fault
                    | ProposalState::Unfinished
                    | ProposalState::Unknown
            );
            // A try that ended takes the card back only once this device's own lines say so.
            let no = match self.shared.stance(r) {
                Stance::Refused(_) => true,
                Stance::Undecided => r.tries > tries && ended,
                Stance::Waits | Stance::Unkept(_) | Stance::Held { .. } | Stance::Going => false,
            };
            let card = key.reference();
            no.then(|| ObjectKey(format!("no:{card}:{}", r.tries)))
        });
        let refused = refused.collect();
        let unanswered = self.said_yes.iter().flat_map(|(key, awaits)| {
            let card = key.reference();
            let naming = drawn
                .iter()
                .filter(|d| d.sources.iter().any(|s| s.to_string() == card))
                .count();
            // A key that is gone is an answer: one more card naming this one takes a key away,
            // and one fewer only adds one.
            let tapped = card.clone();
            let brought =
                (naming + 1..=NAMING).map(move |n| ObjectKey(format!("brought:{tapped}:{n}")));
            let ends = match *awaits {
                Awaits::Yes { tries, stood } => row(key).map(|r| {
                    let untried = r.tries == tries && r.state == stood;
                    let at_it = r.tries == tries + 1 && r.state == ProposalState::Started;
                    let going = r.state.asks() && matches!(self.shared.stance(r), Stance::Going);
                    let start = untried.then(|| ObjectKey(format!("start:{card}")));
                    let own = (untried || at_it).then(|| ObjectKey(card.clone()));
                    let going = going.then(|| ObjectKey(format!("going:{card}")));
                    [own, start, going]
                }),
                Awaits::Fix => None,
            };
            brought.chain(ends.into_iter().flatten().flatten())
        });
        Sealed {
            unanswered: unanswered.collect(),
            refused,
        }
    }

    /// The cards this tab said yes to.
    pub(crate) fn tapped(&self) -> impl Iterator<Item = &Key> {
        let yes = |awaits: &Awaits| matches!(awaits, Awaits::Yes { .. });
        (self.said_yes.iter()).filter_map(move |(key, awaits)| yes(awaits).then_some(key))
    }

    /// Taps the link's card again with the link it was last tapped with.
    #[must_use]
    pub(crate) fn resend(&mut self, link: &Key, row: &ProposalRow) -> Out {
        let sealed = Giving::Sealed {
            note: String::new(),
            seal: Proof::Value {
                secret: Secret::Kept { kept: link.print() },
            },
        };
        self.give(link, row, sealed, Goes::AtOnce)
    }
}

#[cfg(test)]
pub(crate) mod tests {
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
    pub(crate) fn row(state: &str, outcome: &str) -> ProposalRow {
        serde_json::from_value(serde_json::json!({
            "index": 0, "proposal": "p0", "over": suzatary_taps::drawn::over("p0"),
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

    /// The Inbox of a page that heard of `cards`.
    pub(crate) fn opened(cards: &[&str]) -> Answer {
        Answer::Done {
            body: Text::printed(&suzatary_taps::drawn::opening(cards)),
        }
    }

    /// A page's cards once it opened an Inbox that holds the card of [`row`].
    fn reading() -> Cards {
        let mut cards = Cards::default();
        let v = opened(&["p0"]);
        cards.held(Held::Opening, Reading::Val { v });
        cards
    }

    /// A fix goes on to its place once its card has moved, and never where it could not be made.
    #[test]
    fn a_fix_goes_on_once_its_card_has_moved() {
        let key = Key {
            conversation: "setup".to_owned(),
            index: 0,
        };
        let standing = row("standing", "");
        let started = row("started", "started at 09:00, open until 09:30");
        let place = "#/conversation/setup".to_owned();
        let tapped = || {
            let mut cards = reading();
            let was = signature(&standing);
            let go = place.clone();
            cards.following.insert(key.clone(), Follow { was, go });
            let fix = Giving::Plain(TapAnswer::Fix);
            cards.give(&key, &standing, fix, Goes::AtOnce);
            cards
        };
        let moment = Asking::Moment {
            key: key.clone(),
            proposal: standing.proposal.clone(),
        };

        let mut cards = tapped();
        let now = Answer::Done {
            body: Text::printed(&1000),
        };
        let out = cards.asked(moment.clone(), now, |_| Some(&standing));
        assert_eq!(out, [], "kept is not performed");
        assert_eq!(cards.shared.stance(&standing), Stance::Going);
        assert_eq!(cards.settled(|_| Some(&started)), [Out::Go(place.clone())]);
        assert_eq!(cards.settled(|_| Some(&started)), [], "said once");

        let mut refused = tapped();
        let words = Answer::Refused {
            status: 403,
            words: "no clock".to_owned(),
        };
        let out = refused.asked(moment, words, |_| Some(&standing));
        assert_eq!(out, []);
        assert_eq!(refused.shared.stance(&standing), Stance::Unkept("no clock"));
        assert_eq!(refused.settled(|_| Some(&started)), []);
    }

    fn stance() -> impl Strategy<Value = Stance<'static>> {
        prop_oneof![
            Just(Stance::Undecided),
            Just(Stance::Waits),
            Just(Stance::Unkept("the phone is full")),
            Just(Stance::Refused("the box said no")),
            any::<u32>().prop_map(|since| Stance::Held {
                since: since.into()
            }),
            Just(Stance::Going),
        ]
    }

    proptest::proptest! {
        /// A card asks exactly while the person's answer is known not to be under way.
        #[test]
        fn a_card_asks_while_no_answer_is_under_way(stance in stance()) {
            let row = row("standing", "");
            let names = crate::named::Known::default();
            let drawn = Drawn {
                conversation: "setup",
                row: &row,
                placed: Placed::Conversation,
                reach: &Reach::Writes,
                offsets: &[],
                names: names.names(None),
                opened: false,
            };
            let key = Key::of("setup", &row);
            let folds = Cards::default().folds_of(&key);
            let parts = view(drawn, &Ui::default(), Entry::default(), &key, stance, folds);
            let asks = match stance {
                Stance::Undecided | Stance::Unkept(_) | Stance::Refused(_) => true,
                Stance::Waits | Stance::Held { .. } | Stance::Going => false,
            };
            prop_assert_eq!(format!("{parts:?}").contains("act-dismiss"), asks);
        }
    }
}
