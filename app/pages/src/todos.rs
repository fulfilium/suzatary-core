//! Home: what to do next, what waits, and how things stand. The rows are the open chain's todos in
//! the order of `suzatary todos open`, which `actions::ordered` states; the page filters it.

mod late;
mod rows;
mod stand;

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use components::layers::Opener;
use components::{Chosen, Count, Disclosure, Fold, Folds, Go, Inset, Label, Shows, button, choice};
use prodrome_json::FromJson;
use prosopon::{Slot, ToastKind, answered, hold, keys, read, watch};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use suzatary_api::wire::{NewTodo, PricesPayload};
use suzatary_base::opaque::{self, Opaque};
use suzatary_cards::wire::cards::Overview;
use suzatary_record::todo::{Cycle, Price, TodoFields};
use suzatary_todo::one_store::Top;
use suzatary_todo::wire::todo::{Entry, EntryState};
use ts_rs::TS;
use viewtree::Attr::{
    AriaControls, AriaExpanded, AriaLabel, Data, Disabled, Hidden, Href, Title, Type,
};
use viewtree::kit::Reading;
use viewtree::{Answer, Node, Program, view};

use self::late::Late;
pub use self::late::{Closing, LateMsg};
pub use self::rows::Spot;
use self::rows::{Shown, Within};
use crate::actions::Actions;
use crate::chrome::{self, Chrome, Masthead, Shape, Width, empty, mark, para};
use crate::editing::{self, EditMsg, Editable, Editing, Stored};
use crate::form::{self, Markup, Refusal};
use crate::forms::Forms;
use crate::held::{Folded, Prices, Unsents};
use crate::layers::{Sheeted, raised};
use crate::level::{LevelMsg, Levelling};
use crate::part::Mark;
use crate::pile::{self, Item, Taps};
use crate::places::{Place as To, Question};
use crate::reading::FOLDS;
use crate::runtime::{
    self, Act, ActName, AppEffect, Context, Core, Effect, Gate, Input, KeyKind, Keyed, Listening,
    Local, Register, TodoWrite, When, Written, alert,
};
use crate::settings::Section;
use crate::strip::Route;
use crate::todoparts::{
    self as parts, Acting, Back, Goes, Verb, applicable, finish, headline, is_open, press,
};
use crate::zone::{day_ms, ms as ms_of, utc_ms};

#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "TodosFlags")]
pub struct Flags {
    pub context: Context,
    pub chain: String,
    /// The chains the box serves, first first; the list is titled by them.
    pub served: Vec<String>,
    /// When it was opened, in epoch milliseconds.
    #[ts(type = "number")]
    pub now: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Ord, Eq)]
pub enum Hold {
    Fold,
    Unsent,
    Route,
    Inset,
    Kept(Kept),
    Overview,
    Prices,
}

/// The add sheet's handle: where its focus goes back to.
const ADD_HANDLE: &str = "addhandle";

viewtree::kinded!(Hold: Fold, Unsent, Route, Inset, Kept, Overview, Prices);

/// A register the list keeps of its own: on this device across loads, or in this tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kept {
    /// The folds the viewer set, on this device, per chain.
    Folds,
    /// The todo open in place, in this tab, per chain.
    Opened,
    /// Whether the add sheet is up, in this tab, per chain.
    Sheet,
    /// The group the last todo was added to, on this device.
    Group,
    /// What is typed in the add sheet and not added, in this tab, per chain.
    Draft,
    /// What the setup line last said, on this device: it stands where it stood while the box answers.
    Setup,
}

const KEPT: [Kept; 6] = [
    Kept::Folds,
    Kept::Opened,
    Kept::Sheet,
    Kept::Group,
    Kept::Draft,
    Kept::Setup,
];

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Fold,
    Added,
    Act(parts::Asked),
    Reread,
    Priced,
    /// The level of this goal.
    Level(String),
    /// The new date of this todo, past its deadline.
    NewDate(String),
    /// The edit of this todo.
    Edited(String),
}

viewtree::kinded!(Ask: Fold, Added, Act, Reread, Priced, Level, NewDate, Edited);

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Ord, Eq)]
pub enum Listen {
    Keys,
}

viewtree::kinded!(Listen: Keys);

/// How many actions stand before "More actions".
const NEXT_SHOWN: usize = 5;

/// How many of the search's results are drawn.
const FOUND_SHOWN: usize = 50;

const PAST: &str = "past";
const NEXT: &str = "next";
const MORE: &str = "moreactions";
const WAITING: &str = "waiting";
const FOUND: &str = "search";
const PILE: &str = "pile";

fn measured_chip<M>(e: &Entry) -> Option<Node<M>> {
    let level = (e.authored.as_ref()).filter(|a| a.actor == suzatary_plan::measured::ACTOR)?;
    let title = format!("{} ({})", level.rationale.join(" "), level.at);
    Some(view! { Span "chip" {Title => title} ["measured"] })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum Setup {
    Unknown,
    Finished,
    Unfinished { done: usize, of: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Parent {
    todo: String,
    title: String,
}

/// Which field of the add sheet a refusal is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum About {
    Body,
    Days,
    Whole,
}

#[derive(Debug, Clone)]
struct Sheet {
    body: Markup,
    /// Every how many days it repeats; empty where it is done once.
    days: String,
    parent: Option<Parent>,
    said: (About, Refusal),
}

/// Whether the sheet's last todo is asked of the tab and not yet kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Adding {
    Typing,
    Writing,
}

impl Sheet {
    fn blank() -> Sheet {
        Sheet {
            body: Markup::of(String::new()),
            days: String::new(),
            parent: None,
            said: (About::Whole, Refusal::default()),
        }
    }

    fn read(&self) -> Result<Option<Price>, (About, String)> {
        if self.body.text.trim().is_empty() {
            Err((About::Body, "Say what the todo is.".to_owned()))
        } else {
            match self.days.trim() {
                "" => Ok(None),
                typed => form::days(typed)
                    .map(|days| Some(Price::Recur(Cycle::every(days))))
                    .map_err(|words| (About::Days, words.to_owned())),
            }
        }
    }

    /// Emptied, its field opened again on `body`.
    fn open_on(&mut self, body: String) {
        let mut field = std::mem::replace(&mut self.body, Markup::of(String::new()));
        field.reset(body);
        *self = Sheet {
            body: field,
            ..Sheet::blank()
        };
    }
}

/// What stands in place of the lists while a person looks for a todo.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Search {
    Shut,
    Open(String),
}

/// A place the keyboard can stand on.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Stop {
    Row(Spot),
    /// A line that opens, by its place.
    Line(String),
}

/// The rows of the page, without those already in the pile.
struct Lists<'a> {
    past: Vec<Shown<'a>>,
    next: Vec<Shown<'a>>,
    waiting: Vec<Shown<'a>>,
}

impl<'a> Lists<'a> {
    fn all(self) -> Vec<Shown<'a>> {
        let Self {
            past,
            next,
            waiting,
        } = self;
        past.into_iter().chain(next).chain(waiting).collect()
    }
}

#[derive(Clone)]
pub struct Model {
    context: Context,
    chain: String,
    title: String,
    now: i64,
    fold: Option<Folded>,
    prices: Prices,
    unsent: Unsents,
    taps: Taps,
    shared: String,
    folds: Folds<String, FOLDS>,
    opened: Option<Spot>,
    lift: Fold,
    inset: Inset,
    last: String,
    setup: Setup,
    search: Search,
    /// The registers this tab keeps that were read back since the page opened.
    restored: BTreeSet<Kept>,
    adding: Adding,
    problem: Option<String>,
    cursor: String,
    sheet: Sheet,
    late: Forms<Late>,
    level: Levelling,
    editing: Editing,
}

#[derive(Debug, Clone)]
pub enum SheetMsg {
    Handle,
    Body(String),
    /// The group the todo joins; `""` clears it.
    Group(String),
    Days(String),
    Unparent,
    Add,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Host(Box<Input<Hold, Ask, Listen>>),
    /// A line, by its place, and whether it opens.
    Fold(String, Fold),
    Tap(Spot),
    Find,
    Words(String),
    Act(String, Verb),
    Undo(String, Verb),
    /// The act on this todo that the device still keeps, dropped.
    LetGo(String),
    Under(String),
    Sheet(SheetMsg),
    Late(LateMsg),
    Level(LevelMsg),
    /// The Edit sheet, opened on a todo.
    OpenEdit(String),
    Edit(EditMsg),
    Retry,
}

#[derive(Debug)]
pub enum Todos {}

type Fx = Effect<Ask>;

/// The field name of an opened row's acts.
fn acts_field(id: &str) -> String {
    format!("acts:{id}")
}

impl Model {
    fn open(f: Flags) -> Model {
        Model {
            context: f.context,
            chain: f.chain.clone(),
            title: crate::listname::title(&f.chain, &f.served),
            now: f.now,
            fold: None,
            prices: Prices::default(),
            unsent: Unsents::default(),
            taps: Taps::default(),
            shared: String::new(),
            folds: Folds::new(),
            opened: None,
            lift: Fold::Shut,
            inset: Inset::NONE,
            last: String::new(),
            setup: Setup::Unknown,
            search: Search::Shut,
            restored: BTreeSet::new(),
            adding: Adding::Typing,
            problem: None,
            cursor: String::new(),
            sheet: Sheet::blank(),
            late: Forms::default(),
            level: Forms::default(),
            editing: Forms::default(),
        }
    }

    fn listening(&self) -> Listening<Hold, Ask, Listen> {
        [
            watch(Hold::Fold, Local::Fold),
            watch(Hold::Unsent, Local::Unsent),
            watch(Hold::Route, Local::Route),
            watch(Hold::Inset, Local::Inset),
            hold(Hold::Overview, Question::Overview.path()),
            hold(Hold::Prices, Question::Prices { chain: &self.chain }.path()),
            keys(Listen::Keys, self.wanted_keys()),
        ]
        .into_iter()
        .chain(KEPT.map(|k| watch(Hold::Kept(k), self.local(k))))
        .collect()
    }

    fn kept(&self, k: Kept) -> (String, bool) {
        match k {
            Kept::Folds => (format!("todos.folds/{}", self.chain), true),
            Kept::Opened => (format!("todos.opened/{}", self.chain), false),
            Kept::Sheet => (format!("todos.sheet/{}", self.chain), false),
            Kept::Group => ("todos.group".to_owned(), true),
            Kept::Draft => (format!("todos.draft/{}", self.chain), false),
            Kept::Setup => ("todos.setup".to_owned(), true),
        }
    }

    fn local(&self, k: Kept) -> Local {
        match self.kept(k) {
            (key, true) => Local::Kept { key },
            (key, false) => Local::Ui { key },
        }
    }

    fn keep(&self, k: Kept, value: Value) -> Fx {
        let register = match self.kept(k) {
            (key, true) => Register::Kept { key },
            (key, false) => Register::Ui { key },
        };
        Effect::Other(AppEffect::SetRegister { register, value })
    }

    fn writes(&self) -> bool {
        self.context.gate == Gate::Writes
    }

    fn entries(&self) -> &[Entry] {
        self.fold.as_ref().map_or(&[][..], |f| f.entries.as_slice())
    }

    fn today(&self) -> NaiveDate {
        day_ms(&self.context.offsets, self.at_ms())
    }

    fn fold_of(&self, place: &str) -> Fold {
        self.folds.of(&place.to_owned(), Fold::Shut)
    }

    fn lists<'a>(&self, fold: &'a Folded) -> Lists<'a> {
        let today = self.today().to_string();
        let actions = Actions::of(fold, &self.chain, &today);
        let here = |shown: &Shown<'_>| !self.in_pile(shown.entry());
        Lists {
            past: actions
                .past
                .into_iter()
                .map(Shown::Past)
                .filter(here)
                .collect(),
            next: actions
                .next
                .into_iter()
                .map(Shown::Next)
                .filter(here)
                .collect(),
            waiting: actions
                .waiting
                .into_iter()
                .map(Shown::Waiting)
                .filter(here)
                .collect(),
        }
    }

    /// The last day of the todo `id`, where it has passed.
    fn missed_on(&self, id: &str) -> Option<String> {
        let past = self.lists(self.fold.as_ref()?).past;
        past.into_iter().find_map(|shown| match shown {
            Shown::Past(past) if past.entry.todo == id => Some(past.due.to_owned()),
            Shown::Past(_) | Shown::Next(_) | Shown::Waiting(_) | Shown::Other(_) => None,
        })
    }

    /// Every todo that holds each of `words`: the open ones in the page's order, then the goals,
    /// then the settled ones.
    fn found<'a>(&self, fold: &'a Folded, words: &str) -> Vec<Shown<'a>> {
        let words: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
        let mut found = self.lists(fold).all();
        let listed: BTreeSet<&str> = found
            .iter()
            .map(|shown| shown.entry().todo.as_str())
            .collect();
        let others = || {
            fold.entries
                .iter()
                .filter(|e| !listed.contains(e.todo.as_str()))
        };
        let others: Vec<Shown<'a>> = others()
            .filter(|e| is_open(e))
            .chain(others().filter(|e| !is_open(e)))
            .map(Shown::Other)
            .collect();
        found.extend(others);
        found.retain(|shown| {
            let e = shown.entry();
            let said = format!("{} {}", headline(e), e.todo).to_lowercase();
            words.iter().all(|word| said.contains(word.as_str()))
        });
        found
    }

    /// What the page draws that the keyboard can stand on, in the order it is drawn.
    fn stops(&self) -> Vec<(String, Stop)> {
        let Some(fold) = &self.fold else {
            return Vec::new();
        };
        let row = |place: &str, shown: &Shown<'_>| {
            let spot = Spot::new(place, &shown.entry().todo);
            (spot.key(), Stop::Row(spot))
        };
        if let Search::Open(words) = &self.search
            && !words.trim().is_empty()
        {
            return self
                .found(fold, words)
                .iter()
                .take(FOUND_SHOWN)
                .map(|shown| row(FOUND, shown))
                .collect();
        }
        let Lists {
            past,
            next,
            waiting,
        } = self.lists(fold);
        let (first, more) = next.split_at(next.len().min(NEXT_SHOWN));
        let line =
            |place: &'static str, at: &'static str, rows: &[Shown<'_>]| -> Vec<(String, Stop)> {
                let below = match self.fold_of(place) {
                    Fold::Open => rows,
                    Fold::Shut => &[],
                };
                (!rows.is_empty())
                    .then(|| (place.to_owned(), Stop::Line(place.to_owned())))
                    .into_iter()
                    .chain(below.iter().map(|shown| row(at, shown)))
                    .collect()
            };
        let mut stops = line(PAST, PAST, &past);
        stops.extend(first.iter().map(|shown| row(NEXT, shown)));
        stops.extend(line(MORE, NEXT, more));
        stops.extend(line(WAITING, WAITING, &waiting));
        stops.extend(self.stand_stops(fold, &self.lists(fold).all()));
        stops
    }

    fn entry(&self, todo: &str) -> Option<&Entry> {
        self.entries().iter().find(|e| e.todo == todo)
    }

    fn at_ms(&self) -> i64 {
        self.fold
            .as_ref()
            .and_then(|f| ms_of(&f.at))
            .unwrap_or(self.now)
    }

    fn closed_today(&self, e: &Entry) -> Option<i64> {
        let at = ms_of(&e.at).filter(|_| !is_open(e))?;
        let offsets = &self.context.offsets;
        (day_ms(offsets, at) == day_ms(offsets, self.at_ms())).then_some(at)
    }

    fn placed(&self, e: &Entry) -> Option<pile::Placed> {
        pile::stands(&self.taps, &self.unsent, e, self.closed_today(e)).map(pile::Placed::of)
    }

    fn in_pile(&self, e: &Entry) -> bool {
        matches!(self.placed(e), Some(pile::Placed::Pile(_)))
    }

    fn settled(&self) -> Vec<Item<Msg>> {
        let mut items: Vec<Item<Msg>> = self
            .entries()
            .iter()
            .filter_map(|e| {
                let pile::Placed::Pile(way) = self.placed(e)? else {
                    return None;
                };
                let tap = self.taps.piled(&e.todo);
                let said = match (tap.map(|t| t.goes), e.state) {
                    (Some(Goes::Pile { said }), _) => said,
                    (Some(Goes::List | Goes::Stays) | None, EntryState::Cancelled) => "Cancelled",
                    (
                        Some(Goes::List | Goes::Stays) | None,
                        EntryState::Completed | EntryState::Open,
                    ) => "Done",
                };
                let back = |v| Msg::Undo(e.todo.clone(), v);
                // An act that its hold alone undoes keeps the button's place once it is written.
                let kept = tap.is_some_and(|t| t.acting.hold_ms() > 0);
                let undo = match (way, tap.map(|t| t.acting)) {
                    (pile::Way::Held { .. }, _) => Some(Msg::LetGo(e.todo.clone())),
                    (pile::Way::Done { .. }, _) if !is_open(e) => {
                        Some(Msg::Act(e.todo.clone(), Verb::Reopen))
                    }
                    // While the tap stands, the act is still its to undo.
                    (pile::Way::Going | pile::Way::Done { .. }, Some(Acting::Verb(v))) => {
                        (v.back() == Back::Act).then(|| back(v))
                    }
                    // The tap is retired once a reading shows the act; the row says what it was.
                    (pile::Way::Going, None) => match e.state {
                        EntryState::Completed => Some(back(Verb::Done)),
                        EntryState::Cancelled => Some(back(Verb::Cancel)),
                        EntryState::Open => None,
                    },
                    (
                        pile::Way::Going | pile::Way::Done { .. },
                        Some(Acting::Undo(_) | Acting::UndoLast | Acting::Redo),
                    )
                    | (pile::Way::Done { .. }, None) => None,
                };
                Some(Item {
                    key: e.todo.clone(),
                    title: headline(e),
                    said,
                    source: None,
                    way,
                    undo: undo.filter(|_| self.writes()).map_or(
                        if kept {
                            pile::Undo::Closed
                        } else {
                            pile::Undo::Never
                        },
                        pile::Undo::Sends,
                    ),
                })
            })
            .collect();
        items.sort_by_key(|i| i.way.rank());
        items
    }

    fn wanted_keys(&self) -> BTreeSet<KeyKind> {
        let mut keys = BTreeSet::from([
            KeyKind::Move,
            KeyKind::Open,
            KeyKind::Close,
            KeyKind::Act,
            KeyKind::Undo,
            KeyKind::Redo,
            KeyKind::Search,
            KeyKind::Add,
        ]);
        if self.opened.is_some() || self.search != Search::Shut || !self.cursor.is_empty() {
            keys.insert(KeyKind::Escape);
        }
        keys
    }

    fn update(&mut self, msg: Msg) -> Vec<Fx> {
        match msg {
            Msg::Host(input) => self.heard(*input),
            Msg::Fold(place, want) => {
                self.cursor.clone_from(&place);
                self.fold_to(place, want)
            }
            Msg::Tap(spot) => {
                self.cursor = spot.key();
                let to = (self.opened.as_ref() != Some(&spot)).then_some(spot);
                self.open_row(to)
            }
            Msg::Find => match self.search {
                Search::Shut => self.look(),
                Search::Open(_) => {
                    self.search = Search::Shut;
                    Vec::new()
                }
            },
            Msg::Words(words) => {
                self.search = Search::Open(words);
                Vec::new()
            }
            Msg::Act(todo, verb) => self.press(&todo, verb),
            Msg::Undo(todo, of) => self.act(&todo, Acting::Undo(of)),
            Msg::LetGo(todo) => self.let_go(&todo),
            Msg::Under(todo) => {
                let title = self.entry(&todo).map_or_else(|| todo.clone(), headline);
                self.sheet.parent = Some(Parent { todo, title });
                // The field draws what it was opened on, so a new editor opens on what is typed.
                self.sheet.body.reopen();
                let mut out = self.raise();
                out.push(self.draft());
                out
            }
            Msg::Sheet(m) => self.sheeted(m),
            Msg::Late(m) => self.late(m),
            Msg::Level(m) => self.level.update(&self.chain, m, Ask::Level),
            Msg::OpenEdit(todo) => {
                let mut editing = std::mem::take(&mut self.editing);
                let out = self
                    .stored(&todo)
                    .map_or_else(Vec::new, |stored| editing.open_sheet(&stored));
                self.editing = editing;
                out
            }
            Msg::Edit(m) => {
                let mut editing = std::mem::take(&mut self.editing);
                let rows = self.fold.as_ref();
                let out =
                    editing.update(&self.chain, rows, m, |todo| self.stored(todo), Ask::Edited);
                self.editing = editing;
                out
            }
            Msg::Retry => self.retry(),
        }
    }

    fn stored(&self, todo: &str) -> Option<Stored<'_>> {
        let fold = self.fold.as_ref()?;
        let entry = fold.entry(todo)?;
        Some(Stored {
            entry,
            of: entry.authored.as_ref()?,
            does: if fold.needs(&self.chain).prices() {
                Editable::of(entry, fold.works(todo))
            } else {
                Editable::Holds
            },
            now: utc_ms(self.at_ms()),
        })
    }

    fn look(&mut self) -> Vec<Fx> {
        if self.search == Search::Shut {
            self.search = Search::Open(String::new());
        }
        vec![Effect::Focus {
            field: FOUND.to_owned(),
        }]
    }

    fn fold_to(&mut self, place: String, want: Fold) -> Vec<Fx> {
        self.folds.set(place, want).ok();
        let places: BTreeMap<String, bool> = self
            .folds
            .set_ones()
            .into_iter()
            .map(|(place, fold)| (place, fold == Fold::Open))
            .collect();
        vec![self.keep(Kept::Folds, json!(places))]
    }

    fn open_row(&mut self, to: Option<Spot>) -> Vec<Fx> {
        self.opened = to;
        let kept = match &self.opened {
            Some(Spot { place, todo }) => json!({ "place": place, "todo": todo }),
            None => Value::Null,
        };
        vec![self.keep(Kept::Opened, kept)]
    }

    /// The sheet up, its group the last one used.
    fn raise(&mut self) -> Vec<Fx> {
        self.lift = Fold::Open;
        if self.sheet.parent.is_none() {
            self.sheet.parent = self.preselect();
        }
        vec![
            self.keep(Kept::Sheet, json!(true)),
            Effect::Focus {
                field: "sheetbody".to_owned(),
            },
        ]
    }

    fn preselect(&self) -> Option<Parent> {
        self.holds_group(&self.last)
            .then(|| self.parent_of(self.last.clone()))
    }

    fn holds_group(&self, todo: &str) -> bool {
        self.fold.as_ref().is_some_and(|f| f.groups().holds(todo))
    }

    fn parent_of(&self, todo: String) -> Parent {
        let title = self.entry(&todo).map_or_else(|| todo.clone(), headline);
        Parent { todo, title }
    }

    fn lower(&mut self) -> Vec<Fx> {
        self.lift = Fold::Shut;
        self.sheet.parent = None;
        vec![self.keep(Kept::Sheet, json!(false))]
    }

    fn sheeted(&mut self, m: SheetMsg) -> Vec<Fx> {
        let typed = matches!(
            m,
            SheetMsg::Body(_) | SheetMsg::Group(_) | SheetMsg::Days(_) | SheetMsg::Unparent
        );
        if !matches!(m, SheetMsg::Handle | SheetMsg::Add) {
            self.sheet.said.1.edited();
        }
        let mut out = self.sheet_step(m);
        if typed {
            out.push(self.draft());
        }
        out
    }

    fn draft(&self) -> Fx {
        self.keep(
            Kept::Draft,
            json!({"body": self.sheet.body.text, "group": self.sheet.parent.as_ref().map(|p| p.todo.as_str()), "days": self.sheet.days}),
        )
    }

    fn sheet_step(&mut self, m: SheetMsg) -> Vec<Fx> {
        match m {
            SheetMsg::Handle if self.lift == Fold::Open => self.lower(),
            SheetMsg::Handle => self.raise(),
            SheetMsg::Body(t) => {
                self.sheet.body.text = t;
                Vec::new()
            }
            SheetMsg::Group(g) => {
                self.sheet.parent = Some(self.parent_of(g));
                Vec::new()
            }
            SheetMsg::Days(days) => {
                self.sheet.days = days;
                Vec::new()
            }
            SheetMsg::Unparent => {
                self.sheet.parent = None;
                Vec::new()
            }
            SheetMsg::Add => self.add(),
        }
    }

    fn add(&mut self) -> Vec<Fx> {
        if self.adding != Adding::Typing || !self.writes() {
            return Vec::new();
        }
        let s = &self.sheet;
        let body = s.body.text.trim();
        match s.read() {
            Err((about, why)) => {
                self.sheet.said = (about, Refusal::default());
                self.sheet.said.1.say(&why);
                vec![alert(why)]
            }
            Ok(price) => {
                let todo = NewTodo {
                    fields: TodoFields {
                        body: body.to_owned(),
                        rationale: String::new(),
                        kind: "todo".to_owned(),
                        category: String::new(),
                        price,
                        detail: String::new(),
                        waiting_on: String::new(),
                    },
                    id: None,
                    parent: s.parent.as_ref().map(|p| p.todo.clone()),
                };
                self.sheet.said.1.edited();
                self.adding = Adding::Writing;
                vec![runtime::act(
                    Ask::Added,
                    Act::Write {
                        chain: self.chain.clone(),
                        when: When::Now,
                        hold_ms: 0,
                        write: TodoWrite::Add {
                            todo: Box::new(todo),
                        },
                    },
                )]
            }
        }
    }

    fn act(&mut self, todo: &str, acting: Acting) -> Vec<Fx> {
        self.act_at(todo, acting, When::Now)
    }

    fn act_at(&mut self, todo: &str, acting: Acting, when: When) -> Vec<Fx> {
        if !self.writes() {
            return Vec::new();
        }
        if self.late.open_on(todo).is_some() {
            self.late.forget();
        }
        let (title, links) = self
            .entry(todo)
            .map_or_else(|| (todo.to_owned(), 0), |e| (headline(e), e.stream.len()));
        self.taps
            .take(todo, acting, &title, self.at_ms(), links, &self.unsent);
        vec![parts::Asked::begin(
            &self.chain,
            todo,
            acting,
            when,
            title,
            Ask::Act,
        )]
    }

    fn let_go(&mut self, todo: &str) -> Vec<Fx> {
        self.unsent
            .held
            .remove(todo)
            .map(|held| {
                self.taps.dropped(todo);
                parts::let_go(held.row, Ask::Act(parts::Asked::LetGo))
            })
            .into_iter()
            .collect()
    }

    /// An act of the panel or a key: the todo's own check that it still applies.
    fn press(&mut self, todo: &str, verb: Verb) -> Vec<Fx> {
        let Some(e) = self.entry(todo) else {
            return Vec::new();
        };
        let applies = self.writes() && applicable(e).contains(&verb);
        let (title, links) = (headline(e), e.stream.len());
        let effects = press(&self.chain, e, self.context.gate, verb, Ask::Act);
        if applies {
            let at = self.at_ms();
            self.taps
                .take(todo, Acting::Verb(verb), &title, at, links, &self.unsent);
        }
        effects
    }

    fn heard(&mut self, input: Input<Hold, Ask, Listen>) -> Vec<Fx> {
        match input {
            Input::Context(c) => {
                self.context = c;
                Vec::new()
            }
            Input::Held { ask, reading, .. } => self.held(ask, reading),
            Input::Answered { ask, answer } => self.answered(ask, answer),
            Input::Heard {
                ask: Listen::Keys,
                frame,
                ..
            } => match prodrome_json::from_str::<Keyed>(&frame) {
                Ok(k) => self.key(k),
                Err(_) => Vec::new(),
            },
            Input::Moved { .. }
            | Input::Kept { .. }
            | Input::Changed {
                ask: Listen::Keys, ..
            }
            | Input::Opened { ask: Listen::Keys }
            | Input::Lost { ask: Listen::Keys } => Vec::new(),
        }
    }

    /// A value that does not parse reads as its default. A tab's register is read once, at open:
    /// a later reading echoes the page's own write and could undo a newer one.
    fn kept_read(&mut self, k: Kept, v: &Value) {
        if let (_, false) = self.kept(k)
            && !self.restored.insert(k)
        {
            return;
        }
        match k {
            Kept::Folds => {
                for (k, v) in opaque::typed::<BTreeMap<String, Opaque>>(v).unwrap_or_default() {
                    if let Some(open) = v.as_bool() {
                        self.folds.set(k, Fold::of_open(open)).ok();
                    }
                }
            }
            Kept::Opened => {
                let word = |k: &str| v.get(k).and_then(Value::as_str);
                self.opened = word("place")
                    .zip(word("todo"))
                    .map(|(place, todo)| Spot::new(place, todo));
            }
            Kept::Sheet => self.lift = Fold::of_open(v.as_bool().unwrap_or_default()),
            Kept::Setup => {
                if let (Setup::Unknown, Ok(said)) = (&self.setup, Setup::deserialize(v)) {
                    self.setup = said;
                }
            }
            Kept::Group => v.as_str().unwrap_or_default().clone_into(&mut self.last),
            // A sheet drawn again opens on what was typed into it before, once.
            Kept::Draft => {
                let word = |k: &str| {
                    v.get(k)
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned()
                };
                if self.sheet.body.text.is_empty() && !word("body").is_empty() {
                    self.sheet.body.reset(word("body"));
                    self.sheet.parent = Some(word("group"))
                        .filter(|g| !g.is_empty())
                        .map(|g| self.parent_of(g));
                    self.sheet.days = word("days");
                }
            }
        }
    }

    fn held(&mut self, ask: Hold, reading: Reading<Answer>) -> Vec<Fx> {
        let value = |r: Reading<Answer>| match read::<Opaque>(r) {
            Reading::Val { v } => Some(v.0),
            Reading::Loading | Reading::Error { .. } => None,
        };
        match ask {
            Hold::Fold => {
                match read::<Option<Folded>>(reading) {
                    Reading::Val { v } => {
                        let moved = self.fold.as_ref().map(|f| f.at.clone())
                            != v.as_ref().map(|f| f.at.clone());
                        self.fold = v.map(|fold| self.prices.on(fold));
                        self.problem = None;
                        self.read_taps();
                        if moved {
                            return self.reread();
                        }
                    }
                    Reading::Error { e } => self.problem = Some(e),
                    Reading::Loading => {}
                }
                Vec::new()
            }
            Hold::Unsent => {
                if let Reading::Val { v } = read::<Unsents>(reading) {
                    self.unsent = v;
                    self.read_taps();
                    return self.reread();
                }
                Vec::new()
            }
            Hold::Inset => {
                if let Reading::Val { v } = read::<f64>(reading) {
                    self.inset = Inset::clamped(v);
                }
                Vec::new()
            }
            Hold::Route => {
                let Reading::Val { v } = read::<Route>(reading) else {
                    return Vec::new();
                };
                self.routed(v)
            }
            Hold::Kept(k) => {
                self.kept_read(k, &value(reading).unwrap_or(Value::Null));
                Vec::new()
            }
            Hold::Prices => {
                if let Reading::Val { v } = read::<PricesPayload>(reading) {
                    let pricing = self.prices.heard(v);
                    self.fold = self.fold.take().map(|fold| self.prices.on(fold));
                    return vec![Effect::Other(AppEffect::Core {
                        ask: Ask::Priced,
                        question: Core::Priced {
                            chain: self.chain.clone(),
                            pricing,
                        },
                    })];
                }
                Vec::new()
            }
            Hold::Overview => {
                if let Reading::Val { v } = read::<Overview>(reading) {
                    let lines: Vec<_> = v.groups.iter().flat_map(|g| &g.lines).collect();
                    let done = lines.iter().filter(|l| !l.standing.asks()).count();
                    self.setup = if done == lines.len() {
                        Setup::Finished
                    } else {
                        Setup::Unfinished {
                            done,
                            of: lines.len(),
                        }
                    };
                    return vec![self.keep(Kept::Setup, json!(self.setup))];
                }
                Vec::new()
            }
        }
    }

    fn read_taps(&mut self) {
        self.taps.read(self.fold.as_ref(), &self.unsent);
    }

    /// Retry asks again what the page asked on opening: the fold when it never arrived, else the reading.
    fn retry(&self) -> Vec<Fx> {
        match self.fold {
            None => vec![Effect::Other(AppEffect::Core {
                ask: Ask::Fold,
                question: Core::Fold,
            })],
            Some(_) => self.reread(),
        }
    }

    /// The prices asked again of the fold that moved, once the box has sent any.
    fn reread(&self) -> Vec<Fx> {
        self.prices
            .again(Ask::Reread, &self.chain)
            .into_iter()
            .collect()
    }

    fn routed(&mut self, r: Route) -> Vec<Fx> {
        let mut out = Vec::new();
        // A share is consumed: its words go into the sheet, and the address back to the list's.
        if r.shared.is_empty() {
            self.shared.clear();
        } else if r.shared != self.shared {
            self.shared.clone_from(&r.shared);
            self.sheet.open_on(r.shared);
            out.extend(self.raise());
            out.push(Effect::Replace {
                href: To::Todos.href(),
            });
        }
        out
    }

    fn answered(&mut self, ask: Ask, answer: Answer) -> Vec<Fx> {
        match ask {
            // The fold, or its refusal, arrives through the fold's own watch; the answer only ends the wait.
            Ask::Fold | Ask::Reread | Ask::Priced => Vec::new(),
            Ask::Level(goal) => match answered::<runtime::Kept>(answer) {
                Ok(runtime::Kept {}) => {
                    self.level.saved(&goal);
                    Vec::new()
                }
                Err(words) => self.level.refused(&goal, words),
            },
            Ask::Edited(todo) => match answered::<runtime::Kept>(answer) {
                Ok(runtime::Kept {}) => {
                    self.editing.saved(&todo);
                    vec![editing::saved()]
                }
                Err(words) => self.editing.refused(&todo, words),
            },
            Ask::NewDate(todo) => match answered::<runtime::Kept>(answer) {
                Ok(runtime::Kept {}) => {
                    self.late.saved(&todo);
                    Vec::new()
                }
                Err(words) => self.late.refused(&todo, words),
            },
            Ask::Added => match answered::<Written>(answer) {
                Ok(Written { todo, .. }) => self.added(todo.as_deref()),
                Err(words) => {
                    self.adding = Adding::Typing;
                    self.sheet.said = (About::Whole, Refusal::default());
                    self.sheet.said.1.say(&words);
                    vec![alert(words)]
                }
            },
            Ask::Act(asked) => {
                let at = self.at_ms();
                self.taps.heard(&asked, &answer, at, &self.unsent);
                asked.answered(&self.chain, answer, Ask::Act)
            }
        }
    }

    /// The tab keeps the todo: the sheet goes down and says so, by its id where it has one.
    fn added(&mut self, todo: Option<&str>) -> Vec<Fx> {
        self.adding = Adding::Typing;
        let named = todo.unwrap_or("the todo");
        let said = match &self.sheet.parent {
            Some(p) => format!("added {named} under {}", p.todo),
            None => format!("added {named}"),
        };
        let group = self
            .sheet
            .parent
            .as_ref()
            .map(|p| p.todo.clone())
            .filter(|g| self.holds_group(g));
        self.sheet.open_on(String::new());
        if let Some(group) = &group {
            self.last.clone_from(group);
        }
        let mut out = vec![
            self.keep(Kept::Group, json!(group.unwrap_or_default())),
            self.keep(Kept::Draft, Value::Null),
            Effect::Toast {
                words: said,
                kind: ToastKind::Info,
            },
        ];
        out.extend(self.lower());
        out
    }

    fn cursor_to(&mut self, k: String) -> Vec<Fx> {
        self.cursor.clone_from(&k);
        vec![Effect::Focus { field: k }]
    }

    fn key(&mut self, k: Keyed) -> Vec<Fx> {
        let stops = self.stops();
        let here = stops.iter().position(|(k, _)| *k == self.cursor);
        let stop_here = here.map(|i| stops[i].1.clone());
        let todo_here = match &stop_here {
            Some(Stop::Row(spot)) => Some(spot.todo.clone()),
            Some(Stop::Line(_)) | None => None,
        };
        match k {
            Keyed::Move { by } => {
                if stops.is_empty() {
                    return Vec::new();
                }
                let last = stops.len() - 1;
                let to = match here {
                    None if by > 0 => 0,
                    None => last,
                    Some(i) => {
                        usize::try_from(i64::try_from(i).unwrap_or_default() + i64::from(by))
                            .unwrap_or_default()
                            .min(last)
                    }
                };
                let k = stops[to].0.clone();
                self.cursor_to(k)
            }
            Keyed::Open => match stop_here {
                Some(Stop::Row(spot)) => self.open_row(Some(spot)),
                Some(Stop::Line(place)) => self.fold_to(place, Fold::Open),
                None => Vec::new(),
            },
            Keyed::Close => match stop_here {
                Some(Stop::Row(_)) => self.open_row(None),
                Some(Stop::Line(place)) => self.fold_to(place, Fold::Shut),
                None => Vec::new(),
            },
            Keyed::Act { name } => {
                let Some(e) = todo_here.as_deref().and_then(|id| self.entry(id)) else {
                    return Vec::new();
                };
                let verb = match name {
                    ActName::Done => finish(e),
                    ActName::Tend => Verb::Tend,
                    ActName::Cancel => Verb::Cancel,
                    ActName::Reopen => Verb::Reopen,
                    ActName::Confirm => Verb::Confirm,
                };
                let todo = e.todo.clone();
                match (verb, self.missed_on(&todo)) {
                    (Verb::Done, Some(day)) => self.late(LateMsg::Ask {
                        todo,
                        what: Closing::Done,
                        day,
                    }),
                    (Verb::Done, None)
                    | (Verb::Tend | Verb::Cancel | Verb::Reopen | Verb::Confirm, _) => {
                        self.press(&todo, verb)
                    }
                }
            }
            Keyed::Undo => todo_here
                .map(|t| self.act(&t, Acting::UndoLast))
                .unwrap_or_default(),
            Keyed::Redo => todo_here
                .map(|t| self.act(&t, Acting::Redo))
                .unwrap_or_default(),
            Keyed::Search => self.look(),
            Keyed::Add => self.raise(),
            Keyed::Escape => {
                if self.opened.is_some() {
                    self.open_row(None)
                } else if self.search == Search::Shut {
                    self.cursor.clear();
                    Vec::new()
                } else {
                    self.search = Search::Shut;
                    Vec::new()
                }
            }
        }
    }

    fn sheet_view(&self) -> Vec<Node<Msg>> {
        let s = &self.sheet;
        let groups: Vec<String> = self
            .fold
            .as_ref()
            .map(|f| f.groups().ids().map(str::to_owned).collect())
            .unwrap_or_default();
        let chosen = s
            .parent
            .as_ref()
            .filter(|p| groups.contains(&p.todo))
            .map(|p| p.todo.clone());
        let quiet = Refusal::default();
        let by = |a: About| if s.said.0 == a { &s.said.1 } else { &quiet };
        let subof = view! { P "subof" {Hidden => s.parent.is_none()} [s.parent.as_ref().map(|p| vec![
            viewtree::node::text("A subtodo of "),
            view! { Strong [p.title.as_str()] },
            view! { Button "subofclear" {Type => "button", AriaLabel => "add it as a todo of its own"} @click(Msg::Sheet(SheetMsg::Unparent)) ["×"] },
        ])] };
        let into = (!groups.is_empty()).then(|| {
            let options = groups.iter().map(|g| (g.clone(), Label::from(g.as_str())));
            let act = |g: &String| {
                let is_in = chosen.as_ref() == Some(g);
                Go::Act(Msg::Sheet(if is_in {
                    SheetMsg::Unparent
                } else {
                    SheetMsg::Group(g.clone())
                }))
            };
            vec![
                view! { P "editlabel" ["Add it to a group"] },
                choice(
                    "Add it to a group",
                    &Chosen::Optional(chosen.clone()),
                    options,
                    act,
                ),
            ]
        });
        let head = view! { Div "pickerhead draftform" [
            subof,
            s.body.view("sheetbody", "the todo's action line, in Typst markup", |t| Msg::Sheet(SheetMsg::Body(t))),
            by(About::Body).view(),
            para("meta", "Typst markup: *bold*, _emphasis_, #link(\"https://…\")[text]. The preview is what the list shows."),
            into,
            form::submits(
                &components::Field::new("sheet-days", "Repeats every … days (empty for once)", form::LINE, s.days.as_str())
                    .said(by(About::Days).said()),
                &s.days,
                |days| Msg::Sheet(SheetMsg::Days(days)),
                Some(Msg::Sheet(SheetMsg::Add)),
            ),
            by(About::Whole).view(),
            crate::chats::readonly(&self.context.reach),
            view! { Div "addfoot" [
                view! { Button "addbtn" {Type => "button", Disabled => self.adding != Adding::Typing || !self.writes()} @click(Msg::Sheet(SheetMsg::Add)) [mark(Mark::Plus), "Add todo"] },
            ] },
        ] };
        let edits = self
            .editing
            .view(self.fold.as_ref(), self.today())
            .map(Msg::Edit);
        vec![
            raised(
                Sheeted::Add,
                "Add a todo",
                self.lift,
                self.inset,
                Opener::Field(ADD_HANDLE.to_owned()),
                Msg::Sheet(SheetMsg::Handle),
                || head,
            ),
            raised(
                Sheeted::Edit,
                "Edit",
                self.editing.fold(),
                self.inset,
                self.opened
                    .as_ref()
                    .map_or(Opener::Page, |row| Opener::Field(row.key())),
                Msg::Edit(EditMsg::Shut),
                || edits,
            ),
        ]
    }

    /// Why nothing on this list is ranked, where its groups have no one root.
    fn unranked(&self) -> Option<Node<Msg>> {
        let fold = self.fold.as_ref()?;
        let why = match fold.groups().top() {
            Top::Unranked(why) => why,
            Top::NoGoals | Top::One(_) => return None,
        };
        let said = why.sentence(|goal| {
            fold.entry(goal.as_str())
                .map_or_else(|| goal.to_string(), headline)
        });
        Some(para("unranked", said))
    }

    fn pile_view(&self) -> Option<Node<Msg>> {
        let open = self.fold_of(PILE);
        pile::drawn(
            &self.context.offsets,
            &self.settled(),
            ("todo", "todos"),
            open,
            Msg::Fold(PILE.to_owned(), open.flip()),
        )
    }

    /// A line that counts `rows` and holds them while it is open.
    fn line(
        &self,
        place: &'static str,
        words: &str,
        class: &str,
        at: &str,
        rows: &[Shown<'_>],
    ) -> Option<Node<Msg>> {
        let n = rows.len();
        let open = self.fold_of(place);
        let said = if n == 1 {
            "1 todo".to_owned()
        } else {
            format!("{n} todos")
        };
        (n > 0).then(|| {
            Disclosure::new(
                Shows::from(Label::counted(
                    words,
                    Count {
                        shown: n.to_string(),
                        said,
                    },
                )),
                open,
                format!("body-{place}"),
            )
            .with_button([(Data("field"), place.to_owned())])
            .drawn(class, Msg::Fold(place.to_owned(), open.flip()), || {
                self.rows(at, rows).into_iter().collect()
            })
        })
    }

    fn rows(&self, at: &str, rows: &[Shown<'_>]) -> Option<Node<Msg>> {
        (!rows.is_empty()).then(|| {
            components::rows(rows.iter().map(|shown| self.row(at, shown, Within::List))).into()
        })
    }

    fn to_do(&self, fold: &Folded) -> Node<Msg> {
        let Lists {
            past,
            next,
            waiting,
        } = self.lists(fold);
        let (first, more) = next.split_at(next.len().min(NEXT_SHOWN));
        let nothing = next.is_empty().then(|| {
            view! { Div "nothingnow" [
                empty("Nothing to do now"),
                self.writes().then(|| button("Add a todo", Go::Act(Msg::Sheet(SheetMsg::Handle)))),
            ] }
        });
        let actions = [
            self.line(PAST, "Past the deadline", "listline pastline", PAST, &past),
            self.rows(NEXT, first),
            nothing,
            self.line(MORE, "More actions", "listline", NEXT, more),
            self.line(WAITING, "Waiting", "listline", WAITING, &waiting),
            self.pile_view(),
        ];
        view! { Div "todosparts" [
            view! { Section "todo-next" {AriaLabel => "What to do next"} [actions.into_iter().flatten().collect::<Vec<_>>()] },
            self.stand(fold, &self.lists(fold).all()),
        ] }
    }

    fn results(&self, fold: &Folded, words: &str) -> Node<Msg> {
        let found = self.found(fold, words);
        let more = found.len().saturating_sub(FOUND_SHOWN);
        let shown = &found[..found.len() - more];
        view! { Section "found" {AriaLabel => "What was found"} [
            self.rows(FOUND, shown),
            found.is_empty().then(|| empty("No todo has these words")),
            (more > 0).then(|| para("meta", format!("{more} more. Type another word to see fewer."))),
        ] }
    }

    fn head(&self) -> Node<Msg> {
        let find = match self.search {
            Search::Shut => "Search",
            Search::Open(_) => "Close the search",
        };
        view! { Div "listhead" [
            view! { Div "titlerow" [
                view! { H1 "pagetitle destination" [self.title.as_str()] },
                view! { Button "headtap" {Type => "button", AriaLabel => find, AriaExpanded => expanded(self.search != Search::Shut)} @click(Msg::Find) [mark(Mark::Search)] },
                self.writes().then(|| view! { Button "headtap" {Type => "button", AriaLabel => "Add a todo", AriaControls => "addsheet", AriaExpanded => expanded(self.lift == Fold::Open), Data("field") => ADD_HANDLE} @click(Msg::Sheet(SheetMsg::Handle)) [mark(Mark::Plus)] }),
            ] },
            match &self.search {
                Search::Shut => None,
                Search::Open(words) => Some(form::search(FOUND, "Search todos", words, Msg::Words)),
            },
        ] }
    }

    fn view(&self) -> Node<Msg> {
        let status = match (&self.problem, &self.fold) {
            (Some(e), None) => chrome::Status::Failed {
                e: e.clone(),
                retry: Msg::Retry,
            },
            (None, None) => chrome::Status::Waiting,
            (_, Some(_)) => chrome::Status::Quiet,
        };
        let c = Chrome {
            class: "todospane",
            width: Width::Column,
            title: String::new(),
            masthead: Masthead::Page,
            legend: None,
            now: Vec::new(),
            shape: Shape::Rows,
        };
        // The notices stand in one node ahead of the list, so one answering late never moves the
        // list, which would be drawn anew with its focused cursor.
        let notes: Vec<Node<Msg>> = [
            match &self.setup {
                Setup::Unfinished { done, of } if matches!(self.search, Search::Shut) => Some(view! { P "setupunfinished" [view! { A {Href => To::Settings(Section::Top).href()} [format!("Finish setting up · {done} of {of} done"), mark(Mark::Chevron)] }] }),
                Setup::Unfinished { .. } | Setup::Unknown | Setup::Finished => None,
            },
            self.unranked(),
            self.problem.as_ref().filter(|_| self.fold.is_some()).map(|p| para("problem", p.as_str())),
        ]
        .into_iter()
        .flatten()
        .collect();
        let list = self.fold.as_ref().map(|fold| match &self.search {
            Search::Open(words) if !words.trim().is_empty() => self.results(fold, words),
            Search::Open(_) | Search::Shut => self.to_do(fold),
        });
        let body = std::iter::once(view! { Div "listnotes" [notes] })
            .chain(list)
            .chain(self.sheet_view())
            .collect();
        chrome::page_headed(c, self.head(), status, body)
    }
}

const fn expanded(open: bool) -> &'static str {
    if open { "true" } else { "false" }
}

impl Program for Todos {
    type Model = Model;
    type Msg = Msg;
    type Effect = Fx;
    type Flags = Flags;
    type Slot = Slot<Hold, Ask, Listen>;
    type Sub = runtime::Sub;

    fn init(f: Flags) -> (Model, Vec<Fx>) {
        (Model::open(f), Vec::new())
    }

    crate::runtime::holds_input!();

    fn subscriptions(m: &Model) -> Listening<Hold, Ask, Listen> {
        m.listening()
    }

    fn update(m: &mut Model, msg: Msg) -> Vec<Fx> {
        m.update(msg)
    }

    fn view(m: &Model) -> Node<Msg> {
        m.view()
    }
}
