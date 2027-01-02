//! One todo as a page: a tile beside the list it is opened from, or over it on a phone.

use crate::needs::Listed;
use crate::onscreen;
use crate::part::{Mark, PieKind};
use prosopon::ToastKind;

use chrono::{Datelike as _, Duration, NaiveDate};
use components::layers::Opener;
use components::{
    Disclosure, Fold, Folds, Go, Inset, Leads, Switch, Tick, button, checkbox, mention,
};
use prodrome_json::FromJson;
use std::collections::BTreeMap;
use suzatary_api::wire::{TodoPayload, UpdateTodo};
use suzatary_base::reference::TodoRef;
use suzatary_base::thirty::{Days, Fork, Thirty as Sampled};
use suzatary_record::role::SITUATION;
use suzatary_record::todo::{Patch, TodoPatch};
use suzatary_record::wire::record::SubTodo;
use suzatary_record::wire::{Does, Work};
use suzatary_todo::wire::todo::{
    Authored, AuthoredSource, Calibrated, Entry, FieldChange, FieldDrawing, Holds, Link, Neighbour,
    Reverses, Rich,
};
use suzatary_topics::secretary::build;
use suzatary_topics::wire::topics::{InboxProposalsPayload, InboxState};
use ts_rs::TS;
use viewtree::Attr::{Class, Data, Disabled, Href, Role, Title, Type};
use viewtree::kit::Reading;
use viewtree::node::text;
use viewtree::{Node, Program, view};

use crate::card::NO_SUBJECT;
use crate::chrome::{
    self, Chrome, Masthead, Pressing, Status, Width, chip, link, mark, para, state, told, value,
};

use crate::editing::{self, Editable, Editing, Stored};
pub use crate::editing::{EditMsg, WhenKind};
use crate::form::{self, Refusal};
use crate::held::{Folded, Prices, Unsents};
use crate::layers::{Sheeted, raised};
pub use crate::level::LevelMsg;
use crate::level::{self, Levelling};
use crate::pending::{Asks, Heard, Pending};
use crate::places::{Place, Question};
use crate::restore::{self, Ends, Restore, Restoring};
use crate::runtime::{
    self, Act, AppEffect, Context, Core, Effect, Gate, Input, Kept, Listening, Local, TodoWrite,
    When, Written, alert, pressed,
};
use crate::todoparts::{
    Acting, NEEDED_FIRST, Read, Standing, Undone, Verb, acts, applicable, begin, chips, conflicts,
    event_word, field_word, headline, is_open, kind, let_go, let_go_answered, markup, said, worded,
};
use crate::zone::{Offset, Today, minute, utc_ms};
use prosopon::{Held, Slot, answered, hold, read, watch};
use viewtree::Answer;

const UNDRAWN: &str = "Shown the way it was written, because it could not be drawn.";

#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "TodoFlags")]
pub struct Flags {
    pub context: Context,
    pub chain: String,
    pub id: String,
    #[ts(type = "number")]
    pub now: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hold {
    Page,
    Fold,
    Unsent,
    Proposals,
    Asks,
    Prices,
    Shelf,
    Rested,
    Inset,
}

viewtree::kinded!(Hold: Page, Fold, Unsent, Proposals, Asks, Prices, Shelf, Rested, Inset);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Write {
    Act { acting: Acting },
    Save,
    Defer,
    Tick { line: usize },
    Level,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Written {
        write: Write,
    },
    Undo {
        of: Undone,
    },
    /// A kept act is let go.
    LetGo,
    Built,
    Thirty,
    Reread,
    Day,
}

viewtree::kinded!(Ask: Written, Undo, LetGo, Built, Thirty, Reread, Day);

/// Whether the page must be fetched from the box again: because of a write to this todo that the
/// page may lack, or because the fold gives another number than the page explains. The fetch waits
/// until the replica holds no unsent act of the todo, which is when the box holds the write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owed {
    Nothing,
    Fetch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Parts {
    Level,
    Ahead { read: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown<'a> {
    Typst(&'a str),
    Unconfirmed,
    NoPage,
    Kept,
    OnItsWay,
    Undrawn,
}

const EDIT: &str = "edit";
const DEFER: &str = "defer";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Part {
    Detail,
    Context,
    Provenance,
    History,
}

impl Part {
    const ALL: [Part; 4] = [Part::Detail, Part::Context, Part::Provenance, Part::History];

    fn unset(self) -> Fold {
        match self {
            Part::Detail => Fold::Open,
            Part::Context | Part::Provenance | Part::History => Fold::Shut,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Part::Detail => "detail",
            Part::Context => "context",
            Part::Provenance => "provenance",
            Part::History => "history",
        }
    }
}

#[derive(Debug, Clone)]
enum Deferring {
    Shut,
    Open { day: String, said: Refusal },
}

#[derive(Debug, Clone, PartialEq)]
enum Thirty {
    Unasked,
    Asked(i64),
    Answered { at: i64, said: Result<Days, String> },
}

#[derive(Debug, Clone)]
pub struct Model {
    context: Context,
    chain: String,
    id: String,
    today: Today,
    page: Held<TodoPayload>,
    fold: Reading<Option<Folded>>,
    prices: Prices,
    unsent: Reading<Unsents>,
    resetting: Pressing,
    proposed: usize,
    asks: Heard,
    filing: bool,
    thirty: Thirty,
    note: String,
    editing: Editing,
    inset: Inset,
    defer: Deferring,
    level: Levelling,
    folds: Folds<Part, { Part::ALL.len() }>,
    owed: Owed,
    ticking: BTreeMap<usize, bool>,
    restore: Restore,
}

#[derive(Debug, Clone)]
pub enum DeferMsg {
    Toggle(bool),
    Day(String),
    Send,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Host(Box<Input<Hold, Ask>>),
    Retry,
    Run(Verb),
    Note(String),
    Build,
    OpenEdit,
    Edit(EditMsg),
    Defer(DeferMsg),
    Level(LevelMsg),
    Tick(usize),
    Flip(Part),
    Reset,
    Resetting(Pressing),
}

#[derive(Debug)]
pub enum Todo {}

type Fx = Effect<Ask>;

impl Model {
    #[must_use]
    pub(crate) fn open(f: Flags) -> Model {
        let restore = Restore::new(
            format!("todo/{}/{}", f.chain, f.id),
            Ends::Top,
            Part::ALL
                .into_iter()
                .filter(|p| p.unset() == Fold::Open)
                .map(|p| p.name().to_owned())
                .collect(),
        );
        Model {
            today: Today::at(f.now),
            context: f.context,
            chain: f.chain,
            id: f.id,
            page: Held::loading(),
            fold: Reading::Loading,
            prices: Prices::default(),
            unsent: Reading::Loading,
            resetting: Pressing::Idle,
            proposed: 0,
            asks: Heard::default(),
            filing: false,
            thirty: Thirty::Unasked,
            note: String::new(),
            editing: Editing::default(),
            inset: Inset::NONE,
            defer: Deferring::Shut,
            level: Levelling::default(),
            folds: Folds::new(),
            owed: Owed::Nothing,
            ticking: BTreeMap::new(),
            restore,
        }
    }

    fn listening(&self) -> Listening<Hold, Ask> {
        let [places, resting] = Restore::watching();
        [
            hold(Hold::Page, self.path()),
            watch(Hold::Fold, Local::Fold),
            watch(Hold::Unsent, Local::Unsent),
            watch(Hold::Proposals, Local::Proposals),
            watch(Hold::Asks, Local::Asks),
            hold(Hold::Prices, Question::Prices { chain: &self.chain }.path()),
            watch(Hold::Shelf, places),
            watch(Hold::Rested, resting),
            watch(Hold::Inset, Local::Inset),
            self.today.ends(&self.context.offsets, Ask::Day),
        ]
        .into_iter()
        .collect()
    }

    fn path(&self) -> String {
        Question::Todo {
            chain: &self.chain,
            id: &self.id,
        }
        .path()
    }

    fn writes(&self) -> bool {
        self.context.gate == Gate::Writes
    }

    fn entry(&self) -> Option<&Entry> {
        self.folded().or(self.payload().map(|p| &p.entry))
    }

    fn folded(&self) -> Option<&Entry> {
        self.rows()?.entry(&self.id)
    }

    fn rows(&self) -> Option<&Folded> {
        match &self.fold {
            Reading::Val { v } => v.as_ref(),
            Reading::Loading | Reading::Error { .. } => None,
        }
    }

    /// Whether the parts the box's page holds (why, moves, history) say what the fold says: they
    /// do not once the fold holds an event the page was read without.
    fn parts(&self) -> Parts {
        match (self.folded(), self.payload()) {
            (Some(f), Some(p)) if f.stream != p.entry.stream => Parts::Ahead {
                read: crate::zone::when(&self.context.offsets, &p.at),
            },
            (Some(_) | None, Some(_) | None) => Parts::Level,
        }
    }

    /// The row of the box's page while its number is the todo's number now: the one "Why this
    /// number" explains. None when the fold has an event the page lacks, or a later fold another number.
    fn explained(&self) -> Option<&Entry> {
        let page = self.payload()?;
        let Some((rows, held)) = self.rows().zip(self.folded()) else {
            return Some(&page.entry);
        };
        let later = crate::zone::ms(&rows.at) > crate::zone::ms(&page.at);
        let priced = &page.entry;
        let same_number = Standing::of_entry(held)
            == Standing::of(
                onscreen::at_rows(priced.value),
                priced.on_loop.as_ref(),
                &priced.unlinked,
            );
        (held.stream == page.entry.stream && (!later || same_number)).then_some(&page.entry)
    }

    /// How the page says `e` stands: at the number the box explains, where it explains the one now.
    fn standing<'a>(&'a self, e: &'a Entry) -> Option<Standing<'a>> {
        let prices = match (self.rows(), &self.prices) {
            (Some(_), Prices::Sent { .. }) => Read::Done,
            (None, Prices::Sent { .. }) | (Some(_) | None, Prices::Awaited) => Read::NotYet,
        };
        Standing::of_entry(self.explained().unwrap_or(e)).said(e.state, prices)
    }

    fn dated(&self) -> Option<Node<Msg>> {
        match self.parts() {
            Parts::Ahead { read } => Some(as_of(&read)),
            Parts::Level => None,
        }
    }

    /// How a field of the fold's row is drawn: as the box's typst where the box's page holds the
    /// HTML of this very text, else as its source.
    fn shown<'a>(&self, e: &Entry, key: Option<&'a str>) -> Shown<'a> {
        if e.unconfirmed {
            return Shown::Unconfirmed;
        }
        let Some(page) = self.payload() else {
            return Shown::NoPage;
        };
        let held = key.and_then(|k| {
            let a = page.entry.authored.as_ref()?;
            drawings(&a.rich)
                .into_iter()
                .find(|d| d.name() == Some(k))
                .map(|d| (k, d))
        });
        match (held, self.parts()) {
            (Some((k, FieldDrawing::Drawn { .. })), _) => Shown::Typst(k),
            (Some((_, FieldDrawing::Failed { .. })), _) => Shown::Undrawn,
            (
                Some((_, FieldDrawing::Awaited { .. } | FieldDrawing::Source)) | None,
                Parts::Ahead { .. },
            ) => Shown::Kept,
            (
                Some((_, FieldDrawing::Awaited { .. } | FieldDrawing::Source)) | None,
                Parts::Level,
            ) => Shown::OnItsWay,
        }
    }

    fn payload(&self) -> Option<&TodoPayload> {
        match &self.page.reading {
            Reading::Val { v } => Some(v),
            Reading::Loading | Reading::Error { .. } => None,
        }
    }

    fn build(&self) -> Act {
        Act::Build {
            todo: self.reference(),
        }
    }

    fn reference(&self) -> String {
        suzatary_base::chains::ChainName::new(self.chain.clone())
            .ok()
            .zip(prodrome_data::event::TodoId::new(self.id.clone()).ok())
            .map_or_else(
                || format!("todo:{}/{}", self.chain, self.id),
                |(chain, id)| TodoRef { chain, id }.to_string(),
            )
    }

    fn resample(&mut self) -> Vec<Fx> {
        let asked = match &self.thirty {
            Thirty::Unasked => None,
            Thirty::Asked(at) | Thirty::Answered { at, .. } => Some(*at),
        };
        match self.instant() {
            Some(now) if Some(now) != asked => self.sample(now),
            Some(_) | None => Vec::new(),
        }
    }

    /// A curve that is drawn stands until the answer.
    fn sample(&mut self, at: i64) -> Vec<Fx> {
        match &mut self.thirty {
            Thirty::Answered { at: last, .. } => *last = at,
            Thirty::Unasked | Thirty::Asked(_) => self.thirty = Thirty::Asked(at),
        }
        vec![Effect::Other(AppEffect::Core {
            ask: Ask::Thirty,
            question: Core::Thirty {
                chain: self.chain.clone(),
                id: self.id.clone(),
                ms: at,
            },
        })]
    }

    fn instant(&self) -> Option<i64> {
        crate::zone::ms(&self.rows()?.at)
    }

    fn fold(&self, part: Part) -> Fold {
        self.folds.of(&part, part.unset())
    }

    fn open_names(&self) -> Vec<String> {
        let parts = Part::ALL
            .into_iter()
            .filter(|p| self.fold(*p) == Fold::Open)
            .map(Part::name);
        let edit = (self.editing.fold() == Fold::Open).then_some(EDIT);
        let defer = matches!(self.defer, Deferring::Open { .. }).then_some(DEFER);
        parts.chain(edit).chain(defer).map(str::to_owned).collect()
    }

    fn shelved(&mut self) -> Vec<Fx> {
        let names = self.open_names();
        self.restore.opened(names)
    }

    fn restored(&mut self, restoring: Option<Restoring>) -> Vec<Fx> {
        let Some(restoring) = restoring else {
            return self.shelved();
        };
        let was = |name: &str| restoring.open().iter().any(|n| n == name);
        for part in Part::ALL {
            self.folds.set(part, Fold::of_open(was(part.name()))).ok();
        }
        let mut effects = Vec::new();
        if was(EDIT) {
            effects.extend(self.update(Msg::OpenEdit));
        }
        if was(DEFER) {
            effects.extend(self.update(Msg::Defer(DeferMsg::Toggle(true))));
        }
        effects.extend(restore::effects(Some(restoring)));
        effects
    }

    pub(crate) fn update(&mut self, msg: Msg) -> Vec<Fx> {
        match msg {
            Msg::Host(input) => self.heard(*input),
            Msg::Retry => vec![Effect::Again {
                ask: Ask::Reread,
                path: self.path(),
            }],
            Msg::Note(words) => {
                self.note = words;
                Vec::new()
            }
            Msg::Run(verb) => self.run(Acting::Verb(verb)),
            Msg::Build => {
                if !self.writes() {
                    return Vec::new();
                }
                self.filing = true;
                vec![runtime::act(Ask::Built, self.build())]
            }
            Msg::OpenEdit => {
                let mut editing = std::mem::take(&mut self.editing);
                let out = self
                    .stored()
                    .map_or_else(Vec::new, |stored| editing.open_sheet(&stored));
                self.editing = editing;
                out
            }
            Msg::Edit(m) => {
                let mut editing = std::mem::take(&mut self.editing);
                let out = editing.update(
                    &self.chain,
                    self.rows(),
                    m,
                    |_| self.stored(),
                    |_| Ask::Written { write: Write::Save },
                );
                self.editing = editing;
                out
            }
            Msg::Defer(m) => self.deferred(m),
            Msg::Level(m) => self.level.update(&self.chain, m, |_| Ask::Written {
                write: Write::Level,
            }),
            Msg::Tick(line) => self.tick(line),
            Msg::Flip(part) => {
                self.folds.set(part, self.fold(part).flip()).ok();
                Vec::new()
            }
            Msg::Resetting(p) => {
                self.resetting = p;
                Vec::new()
            }
            Msg::Reset => match (&self.unsent, self.resetting) {
                (_, Pressing::Running) | (Reading::Loading | Reading::Error { .. }, _) => {
                    Vec::new()
                }
                (Reading::Val { v }, Pressing::Idle | Pressing::Asking) => {
                    self.resetting = Pressing::Running;
                    vec![Effect::Other(AppEffect::Reset {
                        losses: v.losses.clone(),
                    })]
                }
            },
        }
    }

    fn stored(&self) -> Option<Stored<'_>> {
        let entry = self.entry()?;
        let page = match &self.page.reading {
            Reading::Val { v } => v,
            Reading::Loading | Reading::Error { .. } => return None,
        };
        Some(Stored {
            entry,
            of: entry.authored.as_ref()?,
            // A todo whose fulfillment its members make has no goals of its own.
            does: if page.parts.is_empty() {
                Editable::of(entry, &page.moves)
            } else {
                Editable::Holds
            },
            now: utc_ms(self.instant().unwrap_or(self.today.now())),
        })
    }

    fn write(&mut self, w: Write, update: UpdateTodo) -> Vec<Fx> {
        if !self.writes() {
            return Vec::new();
        }
        let act = Act::Write {
            chain: self.chain.clone(),
            when: When::Now,
            hold_ms: 0,
            write: TodoWrite::Update {
                update: Box::new(update),
            },
        };
        vec![runtime::act(Ask::Written { write: w }, act)]
    }

    fn run(&mut self, acting: Acting) -> Vec<Fx> {
        if !self.writes() {
            return Vec::new();
        }
        let write = Write::Act { acting };
        let note = self.note.trim().to_owned();
        vec![begin(
            &self.chain,
            &self.id,
            acting,
            When::Now,
            note,
            Ask::Written { write },
        )]
    }

    fn update_todo(&mut self, w: Write, patch: TodoPatch, note: String) -> Vec<Fx> {
        self.write(
            w,
            UpdateTodo {
                todo: self.id.clone(),
                patch,
                note,
            },
        )
    }

    fn tick(&mut self, line: usize) -> Vec<Fx> {
        if !self.writes() {
            return Vec::new();
        }
        let Some(authored) = self.entry().and_then(|e| e.authored.as_ref()) else {
            return Vec::new();
        };
        let lines = self.ticked(&authored.subtodos);
        let Some(now) = lines.get(line).map(|s| s.done) else {
            return Vec::new();
        };
        let subtodos: Vec<suzatary_record::record::SubTodo> = lines
            .into_iter()
            .enumerate()
            .map(|(i, s)| suzatary_record::record::SubTodo {
                done: if i == line { !now } else { s.done },
                body: s.body,
            })
            .collect();
        self.ticking.insert(line, !now);
        self.update_todo(
            Write::Tick { line },
            TodoPatch {
                subtodos: Patch::Set(subtodos),
                ..TodoPatch::default()
            },
            String::new(),
        )
    }

    /// The checklist as the person left it: a line ticked since the page's reading stands as the tick set it, until a
    /// reading holds it.
    fn ticked(&self, lines: &[SubTodo]) -> Vec<SubTodo> {
        lines
            .iter()
            .enumerate()
            .map(|(i, s)| SubTodo {
                done: self.ticking.get(&i).copied().unwrap_or(s.done),
                body: s.body.clone(),
            })
            .collect()
    }

    fn tomorrow(&self) -> String {
        (self.today() + Duration::days(1)).to_string()
    }

    fn deferred(&mut self, m: DeferMsg) -> Vec<Fx> {
        // Every message but a close opens it first: the field is drawn in the shut box too, so it
        // can be typed in before the box's opening is heard.
        if let (DeferMsg::Toggle(true) | DeferMsg::Day(_) | DeferMsg::Send, Deferring::Shut) =
            (&m, &self.defer)
        {
            self.defer = Deferring::Open {
                day: self.tomorrow(),
                said: Refusal::default(),
            };
        }
        let Deferring::Open { day, said } = &mut self.defer else {
            return Vec::new();
        };
        match m {
            DeferMsg::Toggle(true) => Vec::new(),
            DeferMsg::Toggle(false) => {
                self.defer = Deferring::Shut;
                Vec::new()
            }
            DeferMsg::Day(d) => {
                said.edited();
                *day = d;
                Vec::new()
            }
            DeferMsg::Send => match suzatary_base::day::parse_day(day) {
                Err(_) => {
                    let words = "Pick a date to defer to.".to_owned();
                    said.say(&words);
                    vec![alert(words)]
                }
                Ok(to) => {
                    said.edited();
                    self.update_todo(
                        Write::Defer,
                        TodoPatch {
                            defer_to: Patch::Set(to),
                            ..TodoPatch::default()
                        },
                        String::new(),
                    )
                }
            },
        }
    }

    fn today(&self) -> NaiveDate {
        self.today.day(&self.context.offsets)
    }

    fn reread(&mut self) {
        let held: Vec<bool> = self
            .entry()
            .and_then(|e| e.authored.as_ref())
            .map(|a| a.subtodos.iter().map(|s| s.done).collect())
            .unwrap_or_default();
        self.ticking
            .retain(|&line, done| held.get(line) != Some(&*done));
    }

    fn proposals(&self, reading: Reading<Answer>) -> usize {
        let serves = self.reference();
        match read::<InboxProposalsPayload>(reading) {
            Reading::Val { v } => v
                .proposals
                .iter()
                .filter(|p| matches!(p.state, InboxState::Open {}))
                .filter(|p| p.serves.as_ref().is_some_and(|s| s.to_string() == serves))
                .count(),
            Reading::Loading | Reading::Error { .. } => 0,
        }
    }

    fn asks_heard(&mut self, reading: Reading<Answer>) -> Vec<Fx> {
        let Reading::Val { v } = read::<Asks>(reading) else {
            return Vec::new();
        };
        let build = self.build();
        let filed = self.asks.hear(v).contains(&build);
        match self.asks.about(&build) {
            _ if self.filing && filed => {
                self.filing = false;
                vec![Effect::Go {
                    href: Place::conversation(build::CONVERSATION.as_str()).href(),
                }]
            }
            Pending::Refused { .. } => {
                self.filing = false;
                Vec::new()
            }
            Pending::Waiting | Pending::Quiet => Vec::new(),
        }
    }

    fn heard(&mut self, input: Input<Hold, Ask>) -> Vec<Fx> {
        match input {
            Input::Context(c) => {
                self.context = c;
                Vec::new()
            }
            Input::Held {
                ask: Hold::Page,
                reading,
                behind,
                ..
            } => {
                self.page = Held::of(reading, behind);
                self.reread();
                let mut effects = self.rendered();
                if self.payload().is_some() {
                    let restoring = self.restore.drawn();
                    effects.extend(self.restored(restoring));
                }
                effects
            }
            Input::Held {
                ask: Hold::Fold,
                reading,
                ..
            } => {
                self.fold = priced(read(reading), &self.prices);
                self.reread();
                let mut effects = self.resample();
                effects.extend(self.prices.again(Ask::Reread, &self.chain));
                if self.payload().is_some() && self.explained().is_none() {
                    let after = std::mem::replace(&mut self.owed, Owed::Fetch);
                    effects.extend(self.caught_up(after));
                }
                effects
            }
            Input::Held {
                ask: Hold::Prices,
                reading,
                ..
            } => {
                if let Reading::Val { v } = read::<suzatary_api::wire::PricesPayload>(reading) {
                    self.prices.heard(v);
                    let fold = std::mem::replace(&mut self.fold, Reading::Loading);
                    self.fold = priced(fold, &self.prices);
                }
                Vec::new()
            }
            Input::Held {
                ask: Hold::Unsent,
                reading,
                ..
            } => {
                self.unsent = read(reading);
                if self.resetting == Pressing::Running {
                    self.resetting = Pressing::Idle;
                }
                let mut out = self.instant().map_or_else(Vec::new, |at| self.sample(at));
                out.extend(self.caught_up(Owed::Nothing));
                out
            }
            Input::Held {
                ask: Hold::Asks,
                reading,
                ..
            } => self.asks_heard(reading),
            Input::Held {
                ask: Hold::Shelf,
                reading,
                ..
            } => {
                let restoring = self.restore.shelf(reading);
                self.restored(restoring)
            }
            Input::Held {
                ask: Hold::Rested,
                reading,
                ..
            } => self.restore.rested(reading),
            Input::Held {
                ask: Hold::Proposals,
                reading,
                ..
            } => {
                self.proposed = self.proposals(reading);
                Vec::new()
            }
            Input::Held {
                ask: Hold::Inset,
                reading,
                ..
            } => {
                if let Reading::Val { v } = read::<f64>(reading) {
                    self.inset = Inset::clamped(v);
                }
                Vec::new()
            }
            Input::Answered { ask, answer } => self.answered(ask, answer),
            Input::Moved { .. } | Input::Kept { .. } => Vec::new(),
        }
    }

    fn answered(&mut self, ask: Ask, answer: Answer) -> Vec<Fx> {
        match ask {
            Ask::Thirty => {
                match self.thirty {
                    Thirty::Unasked => {}
                    Thirty::Asked(at) | Thirty::Answered { at, .. } => {
                        let said = answered::<Days>(answer);
                        self.thirty = Thirty::Answered { at, said };
                    }
                }
                Vec::new()
            }
            Ask::Built => match answered::<Kept>(answer) {
                Ok(Kept {}) => Vec::new(),
                Err(words) => {
                    self.filing = false;
                    vec![Effect::Toast {
                        words,
                        kind: ToastKind::Error,
                    }]
                }
            },
            Ask::Undo { of } if pressed(&answer) => match of {
                Undone::By(verb) => self.run(Acting::Undo(verb)),
                Undone::LetGo { row } => vec![let_go(row, Ask::LetGo)],
            },
            Ask::LetGo => let_go_answered(answer),
            Ask::Reread | Ask::Undo { .. } => Vec::new(),
            Ask::Day => {
                self.today.heard(answer);
                Vec::new()
            }
            Ask::Written { write } => match answered::<Written>(answer) {
                Ok(Written { row, .. }) => self.done(write, row),
                Err(words) => self.refused(write, words),
            },
        }
    }

    fn refused(&mut self, write: Write, words: String) -> Vec<Fx> {
        if let Write::Tick { line } = write {
            self.ticking.remove(&line);
        }
        let form = match write {
            Write::Save => return self.editing.refused(&self.id, words),
            Write::Level => return self.level.refused(&self.id, words),
            Write::Defer => match &mut self.defer {
                Deferring::Open { said, .. } => Some(said),
                Deferring::Shut => None,
            },
            Write::Act { .. } | Write::Tick { .. } => None,
        };
        match form {
            Some(said) => {
                said.say(&words);
                vec![alert(words)]
            }
            None => vec![Effect::Toast {
                words,
                kind: ToastKind::Error,
            }],
        }
    }

    fn unsent_here(&self) -> bool {
        match &self.unsent {
            Reading::Val { v } => v.todos.contains_key(&self.id),
            Reading::Loading | Reading::Error { .. } => false,
        }
    }

    fn rendered(&self) -> Vec<Fx> {
        let Some(e) = self.payload().map(|p| &p.entry).filter(|e| !e.unconfirmed) else {
            return Vec::new();
        };
        let Some(r) = e.authored.as_ref().map(|a| &a.rich) else {
            return Vec::new();
        };
        let pairs: Vec<(String, String)> = drawings(r)
            .into_iter()
            .filter_map(FieldDrawing::drawn)
            .map(|(key, html)| (key.to_owned(), html.to_owned()))
            .collect();
        if pairs.is_empty() {
            Vec::new()
        } else {
            vec![Effect::Rendered { pairs }]
        }
    }

    /// The box's page asked again where a fetch is owed, by a write or by a number that moved, and
    /// the replica holds no unsent act of this todo; owed `after` the ask. One rule for every order
    /// of a write's answer, the box's taking it and the readings of the replica, which may coalesce:
    /// a reading that shows an unsent act owes a fetch, and the write's own answer fetches at once
    /// where the reading already shows none, still owing one in case that reading was from before
    /// its keep.
    fn caught_up(&mut self, after: Owed) -> Vec<Fx> {
        match &self.unsent {
            Reading::Val { .. } if self.unsent_here() => {
                self.owed = Owed::Fetch;
                Vec::new()
            }
            Reading::Val { .. } if self.owed == Owed::Fetch => {
                self.owed = after;
                vec![Effect::Again {
                    ask: Ask::Reread,
                    path: self.path(),
                }]
            }
            Reading::Val { .. } | Reading::Loading | Reading::Error { .. } => Vec::new(),
        }
    }

    fn done(&mut self, write: Write, row: String) -> Vec<Fx> {
        self.owed = Owed::Fetch;
        let mut out = self.caught_up(Owed::Fetch);
        out.extend(self.told(write, row));
        out
    }

    fn told(&mut self, write: Write, row: String) -> Vec<Fx> {
        match write {
            Write::Act { acting } => {
                self.note.clear();
                let title = self.entry().map_or_else(|| self.id.clone(), headline);
                said(acting, &title, row, |of| Ask::Undo { of })
            }
            Write::Save => {
                self.editing.saved(&self.id);
                vec![editing::saved()]
            }
            Write::Defer => {
                let day = match &self.defer {
                    Deferring::Open { day, .. } => day.clone(),
                    Deferring::Shut => String::new(),
                };
                self.defer = Deferring::Shut;
                vec![Effect::Toast {
                    words: format!("Put off to {day}."),
                    kind: ToastKind::Info,
                }]
            }
            Write::Tick { .. } => Vec::new(),
            Write::Level => {
                self.level.saved(&self.id);
                vec![Effect::Toast {
                    words: "The level is set.".to_owned(),
                    kind: ToastKind::Info,
                }]
            }
        }
    }

    #[must_use]
    pub(crate) fn view(&self) -> Node<Msg> {
        let offsets = &self.context.offsets;
        let entry = self.entry();
        let status = match (&self.page.reading, entry) {
            (Reading::Error { .. }, Some(_)) => Status::Quiet,
            (r, _) => chrome::status(r, None, offsets, Msg::Retry),
        };
        let c = Chrome {
            class: "todoview",
            width: Width::Column,
            title: String::new(),
            masthead: Masthead::Page,
            legend: None,
            now: Vec::new(),
        };
        let (head, body) = match entry {
            Some(e) => (self.head(e), self.body(e)),
            None => (view! { Div "todohead" }, Vec::new()),
        };
        let offline = self.offline().map(|said| state("offlinenote", said));
        chrome::page_headed(c, view! { Div "todomast" [offline, head] }, status, body)
    }

    fn offline(&self) -> Option<String> {
        match (&self.page.reading, &self.page.behind) {
            (Reading::Val { .. }, Some(prosopon::Behind { why: Some(why), .. })) => Some(format!(
                "I could not reach the box ({why}), so this is the page as I last read it."
            )),
            (Reading::Error { e }, _) if self.entry().is_some() => Some(format!(
                "I could not reach the box ({e}), so its words stand here the way they were written."
            )),
            (Reading::Val { .. } | Reading::Loading | Reading::Error { .. }, _) => None,
        }
    }

    fn block<'a>(&self, e: &Entry, key: Option<&'a str>) -> Option<&'a str> {
        match self.shown(e, key) {
            Shown::Typst(k) => Some(k),
            Shown::Unconfirmed | Shown::NoPage | Shown::Kept | Shown::OnItsWay | Shown::Undrawn => {
                None
            }
        }
    }

    fn undrawn(&self, e: &Entry, key: Option<&str>) -> Option<Node<Msg>> {
        matches!(self.shown(e, key), Shown::Undrawn).then(|| told("", UNDRAWN))
    }

    fn head(&self, e: &Entry) -> Node<Msg> {
        let a = e.authored.as_ref();
        let body = a.map(|a| {
            let key = self.block(e, a.rich.body.name());
            view! { Div "todolead" [markup("todobody", key, &a.body)] }
        });
        let note = a.and_then(|a| match self.shown(e, a.rich.body.name()) {
            Shown::Typst(_) | Shown::NoPage | Shown::Kept | Shown::OnItsWay => None,
            Shown::Unconfirmed => Some("Shown the way it was written until you confirm it."),
            Shown::Undrawn => Some(UNDRAWN),
        });
        view! { Div "todohead" [
            self.fulfil(e),
            body,
            e.authored.is_none().then(|| view! { Code "todoid" [e.todo.as_str()] }),
            chips(e),
            self.held_by(),
            note.map(|n| told("", n)),
        ] }
    }

    fn held_by(&self) -> Option<Node<Msg>> {
        let Reading::Val { v: Some(f) } = &self.fold else {
            return None;
        };
        let held: Vec<Node<Msg>> = f
            .groups()
            .holding(&self.id)
            .map(|g| view! { A "chip cat" {Href => Place::Todo(g).href()} [self.titled(g)] })
            .collect();
        (!held.is_empty()).then(|| view! { Div "cardmeta" [held] })
    }

    fn fulfil(&self, e: &Entry) -> Option<Node<Msg>> {
        let needs = match &self.fold {
            Reading::Val { v: Some(f) } => Some(f.needs(&self.chain)),
            Reading::Val { v: None } | Reading::Loading | Reading::Error { .. } => None,
        };
        let own = self.standing(e).map(worded);
        let waiting = needs
            .is_some_and(|n| !n.on(&e.todo).is_empty())
            .then(|| chip("waiting", ""));
        let titled = |todo: &str| self.titled(todo);
        let said = match needs.and_then(|n| n.listed(&e.todo)) {
            None => own.map(|own| view! { Span "todopct" [own] }),
            Some(Listed::Raised { by, .. }) => Some(
                view! { Span "todoraised" [NEEDED_FIRST, view! { A {Href => Place::Todo(by).href()} [titled(by)] }] },
            ),
            Some(Listed::Priced { .. } | Listed::Missed { .. } | Listed::Unpriced) => None,
        };
        (said.is_some() || waiting.is_some()).then(|| view! { Div "todofulfil" [said, waiting] })
    }

    fn body(&self, e: &Entry) -> Vec<Node<Msg>> {
        let payload = self.payload();
        vec![
            self.acts(e),
            self.edit_panel(e),
            Some(self.reading(e)),
            Some(self.content(e)),
            payload.and_then(|p| self.goals(e, &p.moves)),
            payload.and_then(|p| self.noted(p)),
            self.provenance(e),
            conflicts_block(e),
            self.news(),
            claim(e),
            self.proposed(),
            self.curve(e),
            match &self.page.reading {
                Reading::Loading => None,
                Reading::Val { v } => Some(self.history(v)),
                Reading::Error { .. } => Some(told(
                    "",
                    "Its links and its history are on the box, so they are not here now.",
                )),
            },
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn acts(&self, e: &Entry) -> Option<Node<Msg>> {
        if !self.writes() {
            return None;
        }
        let build = self.payload().filter(|p| p.builder.is_some() && is_open(e)).map(|_| {
            let idle = || view! { Button "act act-build" {Type => "button"} @click(Msg::Build) ["Build it"] };
            match self.asks.about(&self.build()).or(self.filing) {
                Pending::Waiting => view! { Span "buildwaiting" ["Building…"] },
                Pending::Refused { e } => view! { Span "buildwaiting" [para("problem", e), idle()] },
                Pending::Quiet => idle(),
            }
        });
        let asks = applicable(e).contains(&Verb::Moot);
        Some(view! { Div "actrow" [
            acts(e, self.context.gate, "", Msg::Run),
            build,
            form::compact("note", "Why, or what next", "Why, or what next", &self.note, Msg::Note, None, None),
            asks.then(|| para("meta", "Cancel leaves its goals where they are. Not needed raises them as if it were done.")),
        ] })
    }

    fn edit_panel(&self, e: &Entry) -> Option<Node<Msg>> {
        e.authored.as_ref().filter(|_| self.writes())?;
        let form = self.editing.view(self.rows(), self.today()).map(Msg::Edit);
        let sheet = raised(
            Sheeted::Edit,
            "Edit",
            self.editing.fold(),
            self.inset,
            Opener::Page,
            Msg::Edit(EditMsg::Shut),
            || form,
        );
        let offered = self.payload().is_none_or(|page| deferrable(e, &page.moves));
        let defer = (is_open(e) && offered).then(|| {
            let tomorrow = self.tomorrow();
            let quiet = Refusal::default();
            let (open, day, said) = match &self.defer {
                Deferring::Shut => (false, &tomorrow, &quiet),
                Deferring::Open { day, said } => (true, day, said),
            };
            let inner = vec![
                view! { Div "draftrow" [
                    form::day("defer-day", "Defer to this date", form::since(self.today()), day, said, |d| Msg::Defer(DeferMsg::Day(d))),
                    view! { Button "addbtn" {Type => "button"} @click(Msg::Defer(DeferMsg::Send)) ["Defer"] },
                ] },
            ];
            view! { Div "why editbox deferbox" [
                Disclosure::new("Defer to…", Fold::of_open(open), "deferbody")
                    .drawn("", Msg::Defer(DeferMsg::Toggle(!open)), || vec![view! { Div "pickerhead draftform" [inner] }]),
            ] }
        });
        Some(
            view! { Div "editpanels" [button("Edit", Go::Act(Msg::OpenEdit)), defer, self.level_box(e), sheet] },
        )
    }

    fn level_box(&self, e: &Entry) -> Option<Node<Msg>> {
        is_goal(e).then_some(())?;
        Some(
            view! { Div "why editbox levelbox" [self.level.view(&e.todo, level::now_of(self.explained().unwrap_or(e))).map(Msg::Level)] },
        )
    }

    fn reading(&self, e: &Entry) -> Node<Msg> {
        let detail = e
            .authored
            .as_ref()
            .filter(|a| !a.detail.is_empty())
            .map(|a| {
                let key = self.block(e, a.rich.detail.name());
                view! { Div "why" [
                    Disclosure::new("Detail", self.fold(Part::Detail), "detailbody")
                        .drawn("", Msg::Flip(Part::Detail), || vec![view! { Div [markup("todobody", key, &a.detail), self.undrawn(e, a.rich.detail.name())] }]),
                ] }
            });
        let parts = self.payload().and_then(|p| parts(&p.parts));
        let why = match self.standing(e) {
            None | Some(Standing::Absent) => None,
            Some(Standing::Value(_) | Standing::OnLoop(_) | Standing::Unlinked(_)) => {
                self.payload().map(|p| {
                    let dated = match self.explained() {
                        Some(_) => None,
                        None => Some(as_of(&crate::zone::when(&self.context.offsets, &p.at))),
                    };
                    why(&p.why, dated)
                })
            }
        };
        view! { Div "reading" [detail, parts, why] }
    }

    fn content(&self, e: &Entry) -> Node<Msg> {
        let Some(a) = &e.authored else {
            return view! { Section [told("", "The words of this todo are not here yet, only what happened to it.")] };
        };
        let rich = |key: Option<&str>, source: &str, class: &str| {
            markup(class, self.block(e, key), source)
        };
        let waiting = (!a.waiting_on.is_empty()).then(|| {
            vec![
                view! { H2 ["Waiting on"] },
                rich(
                    a.rich.waiting_on.name(),
                    &a.waiting_on,
                    "todobody waitingbody",
                ),
                view! { Div [self.undrawn(e, a.rich.waiting_on.name())] },
            ]
        });
        let checklist =
            (!a.subtodos.is_empty()).then(|| vec![view! { H2 ["Checklist"] }, self.checklist(a)]);
        let rationale = (!a.rationale.is_empty()).then(|| {
            let joined = a.rationale.join(" ");
            vec![
                view! { H2 ["The reason given"] },
                match a.rich.rationale.drawn() {
                    None => view! { Ul "rationale" [a.rationale.iter().map(|l| view! { Li [l.as_str()] }).collect::<Vec<_>>()] },
                    Some(_) => rich(a.rich.rationale.name(), &joined, "todobody rationalebody"),
                },
                view! { Div [self.undrawn(e, a.rich.rationale.name())] },
            ]
        });
        let source = a
            .source
            .as_ref()
            .map(|s| vec![view! { H2 ["The mail it came from"] }, source_block(s)]);
        view! { Section "todocontent" [waiting, checklist, rationale, source] }
    }

    fn checklist(&self, a: &Authored) -> Node<Msg> {
        let line = |(i, s): (usize, &SubTodo)| {
            let item = if self.writes() {
                let tick = Tick::from(Switch::from(s.done));
                vec![checkbox(s.body.as_str(), tick, Msg::Tick(i))]
            } else {
                vec![
                    view! { Span "box" [if s.done { "✓" } else { "" }] },
                    view! { Span [s.body.as_str()] },
                ]
            };
            view! { Li {Class => if s.done { "done" } else { "" }} [item] }
        };
        view! { Ul "checklist" [self.ticked(&a.subtodos).iter().enumerate().map(line).collect::<Vec<_>>()] }
    }

    fn provenance(&self, e: &Entry) -> Option<Node<Msg>> {
        let a = e.authored.as_ref()?;
        let who = if a.actor.is_empty() {
            "someone unnamed"
        } else {
            &a.actor
        };
        let on = crate::zone::day(&self.context.offsets, &a.at)
            .map(|d| format!(" on {}", d.format("%b %-d")))
            .unwrap_or_default();
        let class = if e.unconfirmed {
            "provline unconfirmed"
        } else {
            "provline"
        };
        Some(view! { Div {Class => class} [
            Disclosure::new(format!("Written by {who}{on}"), self.fold(Part::Provenance), "provenancebody")
                .drawn("", Msg::Flip(Part::Provenance), || vec![view! { P [if e.unconfirmed {
                    "Not confirmed yet, so the number above does not use it. Confirm it to make it count."
                } else {
                    "Confirmed, so the number above uses it."
                }] }]),
        ] })
    }

    fn reset(&self, lost: usize) -> Node<Msg> {
        match self.resetting {
            Pressing::Idle => {
                view! { Button "sincedismiss" {Type => "button"} @click(Msg::Resetting(Pressing::Asking)) ["Reset this copy from the box"] }
            }
            Pressing::Asking => view! { Div "renewask" [
                view! { Div "proposalconfirm" [format!("Reset this copy from the box? {} not yet sent to the box will be lost.", chrome::counted(lost, "change", "changes"))] },
                view! { Div "answers" [
                    view! { Button "act act-erase confirming" {Type => "button"} @click(Msg::Reset) ["Reset this copy"] },
                    view! { Button "act act-keep" {Type => "button"} @click(Msg::Resetting(Pressing::Idle)) ["Keep this copy"] },
                ] },
            ] },
            Pressing::Running => {
                view! { Button "sincedismiss" {Type => "button", Disabled => true} ["Resetting this copy…"] }
            }
        }
    }

    /// What this tab wrote on what the box no longer holds, and what waits for this device's
    /// trust. A refusal is named on the left-out line, not here.
    fn news(&self) -> Option<Node<Msg>> {
        let Reading::Val { v: u } = &self.unsent else {
            return None;
        };
        let refusal = (u.stranded > 0).then(|| {
            view! { Div "sincebox refusedbox" {Role => "alert"} [
                view! { P "sincewhat" [format!("{} of this browser's unsent acts cannot be sent: the box has replaced what {} made on.", u.stranded, suzatary_base::spelling::plural(u.stranded, "it was", "they were"))] },
                view! { P "sincewhat losses" [format!("A reset drops every change this browser holds that has not reached the box: {} in all.", u.losses.len())] },
                self.reset(u.losses.len()),
            ] }
        });
        let waiting = (u.waiting > 0).then(|| {
            view! { Div "sincebox waitingbox" {Role => "status"} [view! { P "sincewhat" [format!(
                "{} of this browser's {} {} for this device to be trusted; nothing is lost, and {} once it is.",
                u.waiting,
                suzatary_base::spelling::plural(u.waiting, "act", "acts"),
                suzatary_base::spelling::plural(u.waiting, "waits", "wait"),
                suzatary_base::spelling::plural(u.waiting, "it goes", "they go")
            )] }] }
        });
        (refusal.is_some() || waiting.is_some()).then(|| view! { Div "news" [refusal, waiting] })
    }

    fn proposed(&self) -> Option<Node<Msg>> {
        let n = self.proposed;
        (n > 0).then(|| {
            view! { P "proposednote" {Role => "status"} [
                format!("{n} proposed change{} to this todo {} waiting in the ", suzatary_base::spelling::plural(n, "", "s"), suzatary_base::spelling::plural(n, "is", "are")),
                link("", Place::Inbox(""), "Inbox"),
                ". Nothing here reflects it until you tap it.",
            ] }
        })
    }

    fn titled(&self, todo: &str) -> String {
        let entry = match &self.fold {
            Reading::Val { v: Some(f) } => f.entry(todo),
            Reading::Val { v: None } | Reading::Loading | Reading::Error { .. } => None,
        };
        entry.map_or_else(|| todo.to_owned(), headline)
    }

    fn goals(&self, e: &Entry, candidates: &[Work]) -> Option<Node<Msg>> {
        let (_, rest) = candidates.split_first()?;
        let only_due = candidates.iter().all(|work| work.goals.is_empty());
        let heading = if only_due {
            "Deadline"
        } else {
            "What it does for goals"
        };
        Some(view! { Section "todomoves" [
            view! { H2 [heading] },
            self.dated(),
            (!rest.is_empty()).then(|| told("", "Two writes disagree. Each is shown; the next write settles it.")),
            candidates.iter().map(|work| self.work(e, work)).collect::<Vec<_>>(),
        ] })
    }

    fn work(&self, e: &Entry, work: &Work) -> Node<Msg> {
        let due = work.due.as_deref().map(|day| self.day(day));
        let ahead = work.goals.iter().any(|does| does.missed.is_some());
        view! { Div "goalworks" [
            due.as_ref().filter(|_| !ahead).map(|day| told("", format!("Due {day}"))),
            work.goals.iter().map(|does| self.goal(e, does, due.as_deref())).collect::<Vec<_>>(),
        ] }
    }

    fn goal(&self, e: &Entry, does: &Does, due: Option<&str>) -> Node<Msg> {
        let fork = is_open(e).then(|| self.fork(&does.goal)).flatten();
        let level = |line: &str, label: String, level: Option<f64>| {
            let class = if fork.is_some() { line } else { "" };
            view! { Div "goallevel" [
                view! { Dt {Class => class} [label] },
                view! { Dd [level.map_or_else(|| "no level".to_owned(), |level| format!("{:.0}%", level * 100.0))] },
            ] }
        };
        let ways = is_open(e).then(|| {
            [
                Some(level("goaldone", "With this done".to_owned(), does.done)),
                does.missed.map(|missed| {
                    let label = due.map_or_else(
                        || "If nobody does it".to_owned(),
                        |day| format!("If not done by {day}"),
                    );
                    level("goalleft", label, Some(missed))
                }),
            ]
        });
        view! { Div "goalwork" [
            view! { H3 [view! { A {Href => Place::Todo(&does.goal).href()} [self.titled(&does.goal)] }] },
            view! { Dl "goallevels" [
                level("", "Now".to_owned(), does.now),
                ways.into_iter().flatten().flatten().collect::<Vec<_>>(),
            ] },
            fork.map(|fork| crate::part::part(&does.goal, &crate::part::Part::Fork { fork: fork.clone() })),
        ] }
    }

    /// The two lines of a goal, once they are read from the events its numbers were read from; the
    /// numbers stand without them.
    fn fork(&self, goal: &str) -> Option<&Fork> {
        let numbers = &self.payload()?.entry.stream;
        match &self.thirty {
            Thirty::Answered { said: Ok(days), .. } if days.stream == *numbers => {
                let of = days.goals.iter().find(|of| of.goal == goal);
                of.map(|of| &of.fork)
            }
            Thirty::Unasked | Thirty::Asked(_) | Thirty::Answered { .. } => None,
        }
    }

    /// `YYYY-MM-DD` as `31 March`, with its year where that is not this one.
    fn day(&self, day: &str) -> String {
        day.parse::<NaiveDate>().map_or_else(
            |_| day.to_owned(),
            |day| {
                let year = day.year() == self.today().year();
                day.format(if year { "%-d %B" } else { "%-d %B %Y" })
                    .to_string()
            },
        )
    }

    fn curve(&self, e: &Entry) -> Option<Node<Msg>> {
        match self.standing(e) {
            Some(Standing::Value(_)) => {}
            None | Some(Standing::Absent | Standing::OnLoop(_) | Standing::Unlinked(_)) => {
                return None;
            }
        }
        let inside = match &self.thirty {
            Thirty::Unasked => return None,
            Thirty::Asked(_) => components::waiting(chrome::LOADING),
            Thirty::Answered { said: Err(e), .. } => para("problem", format!("No curve: {e}")),
            Thirty::Answered { said: Ok(days), .. } => match &days.own {
                Sampled::Nothing => return None,
                Sampled::Unheld => told(
                    "",
                    "This device does not have the history of this todo yet. The curve comes with it.",
                ),
                Sampled::Drawn { drawn } => crate::part::part(
                    &self.id,
                    &crate::part::Part::Curve {
                        drawn: drawn.clone(),
                    },
                ),
            },
        };
        Some(view! { Section "pricebox" [
            view! { H2 "priceheading" ["The next 30 days"] },
            view! { Div "curvebox" [inside] },
        ] })
    }

    fn noted(&self, p: &TodoPayload) -> Option<Node<Msg>> {
        let held = crate::todoparts::reaching_from(
            &p.context,
            &self.id,
            &|todo| self.titled(todo),
            self.fold(Part::Context),
            "contextrest",
            Msg::Flip(Part::Context),
        )?;
        Some(view! { Section "todocontext" [
            view! { H2 ["Context"] },
            held,
        ] })
    }

    fn neighbour(&self, n: &Neighbour) -> Node<Msg> {
        view! { A "linkrow" {Data("todo") => n.todo.clone(), Href => Place::Todo(&n.todo).href()} [
            // The prices this page reads do not fill a link's number, so an absent one is one not read.
            Standing::of_neighbour(n)
                .said(n.state, Read::NotYet)
                .map_or_else(|| view! { Span "mark" }, |s| value(s, PieKind::Judgement)),
            view! { Span "linktitle" [self.titled(&n.todo)] },
            chip(&serde_json::to_value(n.state).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default(), if n.state == suzatary_todo::wire::todo::EntryState::Open { "" } else { "done" }),
            n.unconfirmed.then(|| chip("unconfirmed", "prov")),
            mark(Mark::Chevron),
        ] }
    }

    fn links(&self, p: &TodoPayload) -> Option<Node<Msg>> {
        let half = |ns: &[Neighbour], head: &str| {
            (!ns.is_empty()).then(|| {
                vec![
                    view! { H3 "linkhead" [format!("{head} ({})", ns.len())] },
                    view! { Div "linklist" [ns.iter().map(|n| self.neighbour(n)).collect::<Vec<_>>()] },
                ]
            })
        };
        let (out, back) = (
            half(&p.links.out, "Links to"),
            half(&p.links.inward, "Linked from"),
        );
        (out.is_some() || back.is_some()).then(|| {
            view! { Section "linksection" [
                view! { H2 ["Links"] },
                out,
                back,
                told("", "These come from the words of the todos: one names the other."),
            ] }
        })
    }

    fn calibration(&self, c: &Calibrated) -> Node<Msg> {
        view! { Li "tlitem" [
            view! { Div "tlhead" [
                view! { Strong [self.titled(&c.group)] },
                view! { Span "meta" [format!("{} · {}", minute(&self.context.offsets, &c.at), c.actor)] },
            ] },
            diff(Some(&c.changes)),
        ] }
    }

    fn history(&self, p: &TodoPayload) -> Node<Msg> {
        let n = p.stream.len();
        view! { Div "historyparts" [
            self.links(p),
            view! { Div "history" [
                Disclosure::new(format!("History ({n} {})", suzatary_base::spelling::plural(n, "event", "events")), self.fold(Part::History), "historybody").drawn("", Msg::Flip(Part::History), || vec![view! { Div "historybody" [
                self.dated(),
                told("", "Oldest first."),
                view! { Ol "timeline" [p.stream.iter().map(|l| event(&self.context.offsets, l, p.diffs.get(&l.hash), &p.stream)).collect::<Vec<_>>()] },
                (!p.calibrated.is_empty()).then(|| view! { Div "calibrated" [
                    view! { H3 ["How much it counts in its goals"] },
                    view! { Ul "timeline" [p.calibrated.iter().map(|c| self.calibration(c)).collect::<Vec<_>>()] },
                ] }),
                ] }]),
            ] },
        ] }
    }
}

trait Kinded {
    fn kind(&self) -> &str;
}

impl Kinded for Link {
    fn kind(&self) -> &str {
        match &self.holds {
            Holds::Envelope { kind } | Holds::Event { kind, .. } => kind,
        }
    }
}

fn drawings(r: &Rich) -> [&FieldDrawing; 4] {
    [&r.body, &r.detail, &r.rationale, &r.waiting_on]
}

/// The line over what the box's page holds, where the page is from before what stands above it.
fn as_of(read: &str) -> Node<Msg> {
    told("stale", format!("As of {read}"))
}

fn why(w: &suzatary_todo::reading::Why, dated: Option<Node<Msg>>) -> Node<Msg> {
    use suzatary_todo::reading::{Part, Why};
    fn item(p: &Part) -> Node<Msg> {
        view! { Li [
            view! { Div "node" [p.says.as_str()] },
            (!p.parts.is_empty()).then(|| view! { Ul "tree" [p.parts.iter().map(item).collect::<Vec<_>>()] }),
        ] }
    }
    match w {
        Why::Unpriced { says } => {
            view! { Section "whytree" [view! { H2 ["Why this number"] }, dated, view! { P [says.as_str()] }] }
        }
        Why::Priced {
            heading,
            says,
            parts,
        } => view! { Section "whytree" [
            view! { H2 [heading.as_str()] },
            dated,
            para("says", says.as_str()),
            (!parts.is_empty()).then(|| view! { Ul "tree" [parts.iter().map(item).collect::<Vec<_>>()] }),
        ] },
        Why::Leveled {
            heading,
            says,
            steps,
        } => view! { Section "whytree" [
            view! { H2 [heading.as_str()] },
            dated,
            para("says", says.as_str()),
            view! { Ul "tree" [steps.iter().map(item).collect::<Vec<_>>()] },
        ] },
    }
}

fn source_block(s: &AuthoredSource) -> Node<Msg> {
    let subject = if s.subject.is_empty() {
        NO_SUBJECT
    } else {
        s.subject.as_str()
    };
    let (leads, lost) = if s.hash.is_empty() {
        let lost = "The mail itself was not kept with this todo, so there is nothing to open.";
        (Leads::Nowhere, Some(told("", lost)))
    } else {
        (Leads::To(Place::Message(&s.hash).href()), None)
    };
    let behind = format!("Message from {}, {}", s.sender, s.date);
    view! { Div [mention(subject, leads, behind), lost] }
}

fn claim(e: &Entry) -> Option<Node<Msg>> {
    use suzatary_todo::wire::todo::ClaimedState;
    let claimed = match e.claimed {
        ClaimedState::Agrees => return None,
        ClaimedState::Completed => "completed",
        ClaimedState::Cancelled => "cancelled",
    };
    Some(view! { P "claim" [
        chip(&format!("said to be {claimed}"), "prov"),
        " You have not confirmed this. If it is true, say so here yourself. Until then the number above treats this todo as open.",
    ] })
}

fn short(hash: &str) -> Node<Msg> {
    view! { Code "hash" {Title => hash.to_owned()} [hash.get(..12).unwrap_or(hash)] }
}

/// Whether a deferral takes nothing away: a deadline, and a repeat that a goal is read by, would
/// be lost, and the box refuses it there.
fn deferrable(e: &Entry, works: &[Work]) -> bool {
    !works
        .iter()
        .any(|work| work.due.is_some() || (e.recurring && !work.goals.is_empty()))
}

fn is_goal(e: &Entry) -> bool {
    e.authored.as_ref().is_some_and(|a| kind(a) == SITUATION)
}

fn conflicts_block(e: &Entry) -> Option<Node<Msg>> {
    let cs = conflicts(e);
    if cs.is_empty() {
        return None;
    }
    let states = (e.states.len() > 1).then(|| {
        let said: Vec<String> = e
            .states
            .iter()
            .map(|s| {
                serde_json::to_value(s)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default()
            })
            .collect();
        para(
            "conflictstate",
            format!(
                "One version says {}. It counts as open until you settle it.",
                said.join(" and another says ")
            ),
        )
    });
    let candidates = (e.candidates.len() > 1).then(|| {
        view! { Ol "candidates" [e.candidates.iter().map(|v| view! { Li [
            told("", format!("{}, {}", v.actor, v.at.get(..10).unwrap_or_default())),
            markup("todobody", v.rich.body.drawn().map(|(key, _)| key), &v.body),
        ] }).collect::<Vec<_>>()] }
    });
    let list = view! { Ul "conflictlist" [cs.iter().map(|(kind, hashes)| {
        let mut parts: Vec<Node<Msg>> = vec![view! { Strong [event_word(kind)] }, text(": ")];
        for (i, h) in hashes.iter().enumerate() {
            if i > 0 {
                parts.push(text(", "));
            }
            parts.push(short(h));
        }
        view! { Li [parts] }
    }).collect::<Vec<_>>()] };
    let number = if is_goal(e) {
        "a new level under “Set the level”"
    } else {
        "a new deadline or repeat"
    };
    Some(view! { Section "conflictbox" {Role => "status"} [
        view! { H2 ["Changed in two places"] },
        states,
        candidates,
        list,
        para("conflictwhat", format!("This was changed in two places at once, so you see every version. Save new words under Edit to settle the words, and {number} to settle the number. Until then the number is the most urgent version's.")),
    ] })
}

/// A quoted string is prose and wraps; any other literal is structure, shown whole in its own
/// scroller.
fn printed(v: &str) -> Node<Msg> {
    if v.is_empty() {
        view! { Span "meta" ["—"] }
    } else if v.starts_with(['\'', '"']) {
        view! { Span "prose" [v] }
    } else {
        view! { Code "literal" [v] }
    }
}

fn parts(of: &[suzatary_todo::rule::GroupPart]) -> Option<Node<Msg>> {
    (!of.is_empty()).then(|| {
        view! { Section "groupparts" [
            view! { H2 ["What it is made of"] },
            view! { Ul "rationale" [of.iter().map(|part| view! { Li [
                view! { A {Href => Place::Todo(&part.todo).href()} [part.title.as_str()] },
                part.counts.words().map(|words| format!(", {words}")),
            ] }).collect::<Vec<_>>()] },
        ] }
    })
}

fn diff(changes: Option<&Vec<FieldChange>>) -> Option<Node<Msg>> {
    let changes = changes?;
    if changes.is_empty() {
        return Some(para("meta", "The words are the same as before."));
    }
    Some(
        view! { Dl "diff" [changes.iter().flat_map(|c| if c.before.is_empty() {
            vec![view! { Dt [field_word(&c.field)] }, view! { Dd "now" [printed(&c.after)] }]
        } else {
            vec![
                view! { Dt [field_word(&c.field)] },
                view! { Dd "was" [printed(&c.before)] },
                view! { Dd "now" [view! { Span "arrow" ["→"] }, printed(&c.after)] },
            ]
        }).collect::<Vec<_>>()] },
    )
}

fn reversal(r: &Reverses, stream: &[Link]) -> Option<&'static str> {
    match r {
        Reverses::Nothing => None,
        Reverses::Redo { .. } => Some("redid"),
        Reverses::Undo { of } => Some(
            match stream.iter().find(|l| l.hash == *of).map(Kinded::kind) {
                Some("Completed") => "undid completion",
                Some("Cancelled") => "undid cancellation",
                Some("Reopened") => "undid reopening",
                Some("SpecRevised") => "undid a price change",
                Some("CostRevised") => "undid what it does for a goal",
                Some("GoalRead") => "undid a level",
                Some("Authored") => "undid a change of words",
                Some(_) | None => "undid the previous act",
            },
        ),
    }
}

fn event(
    offsets: &[Offset],
    l: &Link,
    changes: Option<&Vec<FieldChange>>,
    stream: &[Link],
) -> Node<Msg> {
    let (act, meta) = match &l.holds {
        Holds::Envelope { .. } => (None, None),
        Holds::Event {
            actor,
            at,
            reverses,
            ..
        } => (
            reversal(reverses, stream).map(|a| chip(a, "")),
            Some(view! { Span "meta" [format!("{} · {actor}", minute(offsets, at))] }),
        ),
    };
    view! { Li "tlitem" [
        view! { Div "tlhead" [view! { Strong [event_word(l.kind())] }, act, meta] },
        diff(changes),
        view! { Div "hashes" ["hash ", short(&l.hash)] },
    ] }
}

impl Program for Todo {
    type Model = Model;
    type Msg = Msg;
    type Effect = Fx;
    type Flags = Flags;
    type Slot = Slot<Hold, Ask>;
    type Sub = runtime::Sub;

    fn init(f: Flags) -> (Model, Vec<Fx>) {
        (Model::open(f), Vec::new())
    }

    crate::runtime::holds_input!();

    fn subscriptions(m: &Model) -> Listening<Hold, Ask> {
        m.listening()
    }

    fn update(m: &mut Model, msg: Msg) -> Vec<Fx> {
        let mut effects = m.update(msg);
        effects.extend(m.shelved());
        effects
    }

    fn view(m: &Model) -> Node<Msg> {
        m.view()
    }
}

fn priced(fold: Reading<Option<Folded>>, prices: &Prices) -> Reading<Option<Folded>> {
    match fold {
        Reading::Val { v: Some(f) } => Reading::Val {
            v: Some(prices.on(f)),
        },
        other @ (Reading::Val { v: None } | Reading::Loading | Reading::Error { .. }) => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened() -> Model {
        let context = crate::runtime::Context::writer(crate::runtime::Keys::Physical);
        Model::open(Flags {
            context,
            chain: "life".to_owned(),
            id: "renewcard".to_owned(),
            now: 1_788_000_000_000,
        })
    }

    /// Every part of the page keeps the fold the person gave it, all of them at once.
    #[test]
    fn every_part_stands_as_the_person_folded_it() {
        let mut m = opened();
        for part in Part::ALL {
            Todo::update(&mut m, Msg::Flip(part));
        }
        for part in Part::ALL {
            assert_ne!(m.fold(part), part.unset(), "{part:?}");
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Heard {
        Answer,
        Unsent,
        Taken,
    }

    fn hear(m: &mut Model, heard: Heard) -> bool {
        use viewtree::{Answer, Text};
        let unsent = |todos: serde_json::Value| {
            Msg::Host(Box::new(Input::Held {
                whose: viewtree::Whose::Outside,
                at: None,
                ask: Hold::Unsent,
                reading: Reading::Val {
                    v: Answer::Done {
                        body: Text::printed(
                            &serde_json::json!({"todos": todos, "acts": [], "refused": [],
                        "stranded": 0, "losses": [], "waiting": 0, "held": {}}),
                        ),
                    },
                },
                behind: None,
            }))
        };
        let msg = match heard {
            Heard::Answer => Msg::Host(Box::new(Input::Answered {
                ask: Ask::Written { write: Write::Save },
                answer: Answer::Done {
                    body: Text::printed(&serde_json::json!({"row": "r1"})),
                },
            })),
            Heard::Unsent => unsent(serde_json::json!({"renewcard": "Sending"})),
            Heard::Taken => unsent(serde_json::json!({})),
        };
        m.update(msg)
            .iter()
            .any(|e| matches!(e, Effect::Again { .. }))
    }

    /// Every order of a write's answer (at its keep), the box taking it (a reading with nothing
    /// unsent), and the reading that shows it unsent, which comes before the box takes it or is
    /// coalesced away: the page asks the box for its page at or after the box holds the write.
    #[test]
    fn the_page_asks_the_box_again_once_it_holds_the_write_in_every_order() {
        let orders: [&[Heard]; 6] = [
            &[Heard::Answer, Heard::Unsent, Heard::Taken],
            &[Heard::Unsent, Heard::Answer, Heard::Taken],
            &[Heard::Unsent, Heard::Taken, Heard::Answer],
            &[Heard::Answer, Heard::Taken],
            &[Heard::Taken, Heard::Answer],
            &[Heard::Taken, Heard::Answer, Heard::Taken],
        ];
        for order in orders {
            let mut m = opened();
            assert!(
                !hear(&mut m, Heard::Taken),
                "{order:?}: nothing is owed before a write"
            );
            let asked: Vec<bool> = order.iter().map(|h| hear(&mut m, *h)).collect();
            // The box holds it at the first reading of nothing unsent after the write was seen
            // unsent or answered; a reading before both may be from before the keep, so where
            // there is none, only the answer can say it is held.
            let held = (0..order.len())
                .find(|&i| {
                    order[i] == Heard::Taken && order[..i].iter().any(|h| *h != Heard::Taken)
                })
                .unwrap_or_else(|| order.iter().rposition(|h| *h == Heard::Answer).unwrap_or(0));
            assert!(
                asked[held..].iter().any(|a| *a),
                "{order:?}: asked {asked:?}, never at or after the box held it"
            );
        }
    }
}
