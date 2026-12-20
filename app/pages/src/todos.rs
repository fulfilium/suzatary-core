//! Home: the open chain's todos as one tree, grown and priced by the core in the tab's worker.
//! The last tree drawn stays while the next is asked.

use crate::part::{Mark, PieKind};
use components::layers::Opener;
use components::sheet::Sheet as Panel;
use components::{
    Chosen, Component, Disclosure, Fold, Folds, Header, Inset, Pick, Press, Role, Share, Switch,
    Toggle,
};
use prodrome_json::FromJson;
use prosopon::ToastKind;
use std::collections::{BTreeMap, BTreeSet};
use suzatary_todo::wire::todo::EntryState;

use serde::Serialize;
use serde_json::{Value, json};
use suzatary_api::wire::{BriefingsPayload, NewTodo, PricesPayload};
use suzatary_base::opaque::{self, Opaque};
use suzatary_base::tree::Tree;
use suzatary_cards::wire::cards::Overview;
use suzatary_record::todo::{Price, TodoFields};
use suzatary_todo::wire::todo::{Entry, Fulfillment};
use ts_rs::TS;
use viewtree::Attr::{
    AriaControls, AriaCurrent, AriaExpanded, AriaLabel, AriaPressed, Class, Data, Disabled, Hidden,
    Href, Id, Title, Type,
};
use viewtree::kit::{Reading, para};
use viewtree::node::slot;
use viewtree::{Node, Program, view};

use crate::chrome::{self, Chrome, Masthead, Shape, Width, chip, empty, mark, percent, value};

use crate::form::{self, Markup, PriceMsg, Pricing};
use crate::held::{Folded, Prices, Unsents};
use crate::needs::{Listed, Needs};
use crate::needsyou::Route;
use crate::pile::{self, Item, Taps};
use crate::places::{Place as To, Question};
use crate::runtime::{
    self, Act, ActName, Added, AppEffect, Context, Core, Due, Effect, Gate, Input, KeyKind, Keyed,
    Listening, Local, Opens, Placed, PlacedWorth, Register, alert,
};
use crate::settings::Section;
use crate::todoparts::{
    self as parts, Acting, Goes, Standing, Verb, acts, applicable, conflicts, finish, gained,
    headline, is_open, kind, moving, press, title,
};
use crate::zone::{day_ms, ms as ms_of};
use prosopon::{Slot, answered, hold, keys, read, watch};
use viewtree::Answer;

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
    Waiting,
    Route,
    Inset,
    Kept(Kept),
    Briefings,
    Overview,
    Prices,
}

/// The add sheet's handle: where its focus goes back to.
const ADD_HANDLE: &str = "addhandle";

viewtree::kinded!(Hold: Fold, Unsent, Waiting, Route, Inset, Kept, Briefings, Overview, Prices);

/// A register the list keeps of its own: on this device across loads, or in this tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kept {
    Filter,
    By,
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
}

const KEPT: [Kept; 7] = [
    Kept::Filter,
    Kept::By,
    Kept::Folds,
    Kept::Opened,
    Kept::Sheet,
    Kept::Group,
    Kept::Draft,
];

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    /// The reading of the objects the tab holds, at the fold's instant.
    Reading {
        at: String,
    },
    /// By number, since a term's JSON does not come back as it went (`-4.0` reads as `-4`).
    Tree {
        n: u32,
    },
    Fold,
    Added,
    Act(parts::Asked),
}

viewtree::kinded!(Ask: Reading, Tree, Fold, Added, Act);

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Ord, Eq)]
pub enum Listen {
    Keys,
}

viewtree::kinded!(Listen: Keys);

/// How the list groups; ancestry nests under each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, FromJson)]
#[serde(rename_all = "lowercase")]
pub enum Grouping {
    Groups,
    Urgency,
    Flat,
}

impl Grouping {
    fn key(self) -> &'static str {
        match self {
            Grouping::Groups => "groups",
            Grouping::Urgency => "urgency",
            Grouping::Flat => "flat",
        }
    }
}

const GROUPINGS: [(Grouping, &str); 3] = [
    (Grouping::Groups, "Groups"),
    (Grouping::Urgency, "Urgency"),
    (Grouping::Flat, "Flat"),
];

/// Which lifecycle states the list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, FromJson, Default)]
#[serde(rename_all = "lowercase")]
pub enum States {
    #[default]
    Open,
    Done,
    All,
}

/// Any value, or one exact value, since `""` is itself a value: no kind, or no group.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Choice {
    #[default]
    Any,
    Is(String),
}

impl Place {
    /// The group a top-level section stands for, `""` for the one that holds the rest.
    fn section(&self) -> Option<&str> {
        match self {
            Place::Todo(group) | Place::Situation(group) => Some(group),
            Place::Unattached => Some(""),
            Place::All | Place::Sections | Place::Root(_) | Place::Band(_) => None,
        }
    }
}

impl Choice {
    /// Whether a top-level section is the one chosen.
    fn shows(&self, place: &Place) -> bool {
        place.section().is_some_and(|section| self.takes(section))
    }

    fn takes(&self, v: &str) -> bool {
        match self {
            Choice::Any => true,
            Choice::Is(c) => c == v,
        }
    }
}

/// What the list is narrowed to, kept on this device as its print.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Filter {
    states: States,
    /// The one section the list draws, by its group; `""` is the last section, "Todos".
    section: Choice,
    kind: Choice,
    query: String,
    attention: bool,
    waiting: bool,
    dated: bool,
}

impl Filter {
    fn of(v: &Value) -> Filter {
        let choice = |k: &str| {
            v.get(k)
                .and_then(Value::as_str)
                .map_or(Choice::Any, |c| Choice::Is(c.to_owned()))
        };
        let flag = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or_default();
        Filter {
            states: v
                .get("state")
                .and_then(|s| opaque::typed(s).ok())
                .unwrap_or_default(),
            section: choice("section"),
            kind: choice("kind"),
            query: v
                .get("query")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            attention: flag("attention"),
            waiting: flag("waiting"),
            dated: flag("dated"),
        }
    }

    fn print(&self) -> Value {
        let choice = |c: &Choice| match c {
            Choice::Any => Value::Null,
            Choice::Is(v) => json!(v),
        };
        json!({"state": self.states, "section": choice(&self.section), "kind": choice(&self.kind),
            "query": self.query, "attention": self.attention, "waiting": self.waiting, "dated": self.dated})
    }

    /// What narrows the list, in words; nothing for the default.
    fn narrowing(&self) -> Vec<String> {
        let named = |c: &Choice, none: &str| match c {
            Choice::Any => None,
            Choice::Is(v) if v.is_empty() => Some(none.to_owned()),
            Choice::Is(v) => Some(v.clone()),
        };
        [
            match self.states {
                States::Open => None,
                States::Done => Some("Done".to_owned()),
                States::All => Some("Open and done".to_owned()),
            },
            named(&self.section, "todos"),
            named(&self.kind, "no kind"),
            self.attention.then(|| "needs a look".to_owned()),
            self.waiting.then(|| "waiting".to_owned()),
            self.dated.then(|| "dated".to_owned()),
            (!self.query.trim().is_empty()).then(|| format!("“{}”", self.query.trim())),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    pub(crate) fn takes(&self, e: &Entry, now: i64) -> bool {
        let done = !is_open(e);
        let states = match self.states {
            States::Open => !done,
            States::Done => done,
            States::All => true,
        };
        let a = e.authored.as_ref();
        let needle = self.query.trim().to_lowercase();
        states
            && (!self.attention || e.unconfirmed || !conflicts(e).is_empty())
            && (!self.waiting || a.is_some_and(|a| !a.waiting_on.is_empty()))
            && (!self.dated
                || a.and_then(|a| a.spec.as_deref())
                    .is_some_and(|s| dated(s, now)))
            && self.kind.takes(a.map_or("", kind))
            && (needle.is_empty()
                || format!("{}\n{}", e.todo, a.map_or("", |a| a.body.as_str()))
                    .to_lowercase()
                    .contains(&needle))
    }
}

const FORTNIGHT_MS: i64 = 14 * 86_400_000;

/// Any `Decay` of the spec whose end falls in the fortnight from `now`, both ends in.
fn dated(spec: &Value, now: i64) -> bool {
    decay_ends(spec).any(|at| at >= now && at <= now + FORTNIGHT_MS)
}

/// When [`dated`] next reads otherwise for one of `specs` after `now`: an end enters the
/// fortnight a fortnight before it and leaves it a millisecond after it. `None` for never.
pub(crate) fn dated_next<'a>(specs: impl Iterator<Item = &'a Value>, now: i64) -> Option<i64> {
    specs
        .flat_map(decay_ends)
        .flat_map(|at| [at - FORTNIGHT_MS, at + 1])
        .filter(|&edge| edge > now)
        .min()
}

/// The end of every `Decay` in a spec, epoch milliseconds.
fn decay_ends(spec: &Value) -> Box<dyn Iterator<Item = i64> + '_> {
    let own = (spec.get("kind").and_then(Value::as_str) == Some("decay"))
        .then(|| spec.get("endDate").and_then(Value::as_str).and_then(ms_of))
        .flatten();
    Box::new(own.into_iter().chain(children(spec).flat_map(decay_ends)))
}

/// Every term a term's fields hold, read structurally.
fn children(t: &Value) -> Box<dyn Iterator<Item = &Value> + '_> {
    match t {
        Value::Object(o) => Box::new(
            o.iter()
                .filter(|(k, _)| k.as_str() != "kind")
                .flat_map(|(_, v)| within(v)),
        ),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            Box::new(std::iter::empty())
        }
    }
}

fn within(v: &Value) -> Box<dyn Iterator<Item = &Value> + '_> {
    match v {
        Value::Object(o) if o.contains_key("kind") => Box::new(std::iter::once(v)),
        Value::Object(o) => Box::new(o.values().flat_map(within)),
        Value::Array(xs) => Box::new(xs.iter().flat_map(within)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {
            Box::new(std::iter::empty())
        }
    }
}

/// A node's worth: a number, `∅`, `∅` until a referred chain is held, a todo on a loop with the
/// Prodrome's sentence, or why it does not link.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Worth {
    Value(f64),
    Absent,
    NotYet(String),
    OnLoop(String),
    Unlinked(String),
    /// An open action of a store that prices, as `suzatary todos open` reads it.
    Listed(Listed),
}

impl Worth {
    /// A row's value as the screen shows it: a whole percent, `∅`, a loop, or one that does not
    /// link.
    pub(crate) fn of(e: &Entry) -> Worth {
        match Standing::of_entry(e) {
            Standing::Value(v) => Worth::Value(whole(v)),
            Standing::Absent => Worth::Absent,
            Standing::NotYet(chain) => Worth::NotYet(chain.to_owned()),
            Standing::OnLoop(text) => Worth::OnLoop(text.to_owned()),
            Standing::Unlinked(why) => Worth::Unlinked(why.to_owned()),
        }
    }

    /// Its mark at the head of a line: a listed action's gain, else its value's pie and percent.
    fn mark<M>(&self) -> Node<M> {
        let standing = match self {
            Worth::Value(v) => Standing::Value(*v),
            Worth::Absent => Standing::Absent,
            Worth::NotYet(chain) => Standing::NotYet(chain),
            Worth::OnLoop(text) => Standing::OnLoop(text),
            Worth::Unlinked(why) => Standing::Unlinked(why),
            Worth::Listed(listed) => {
                let (said, title) = gained(listed);
                return view! { Span "mark" {Title => title} [view! { Span "markpct" [said] }] };
            }
        };
        value(standing, PieKind::Judgement)
    }

    /// The list's order, most urgent first: a total order over every worth. A listed action stands
    /// at its exact price, the number `suzatary todos open` orders by, never a rounding of it.
    pub(crate) fn by_urgency(&self, other: &Worth) -> std::cmp::Ordering {
        self.urgency().total_cmp(&other.urgency())
    }

    /// A loop and unlinked sort first; `∅` and an action with no price after every value, and
    /// one not yet priced after that.
    fn urgency(&self) -> f64 {
        match self {
            Worth::Value(v) => *v,
            Worth::Listed(listed) => listed.price().unwrap_or(f64::MAX),
            Worth::Absent => f64::MAX,
            Worth::NotYet(_) => f64::INFINITY,
            Worth::OnLoop(_) | Worth::Unlinked(_) => -1.0,
        }
    }

    fn band(&self) -> Band {
        match self {
            Worth::Value(v) => Band::of(*v),
            Worth::Listed(listed) => listed.price().map_or(Band::Unpriced, Band::of),
            Worth::Absent | Worth::NotYet(_) => Band::Unpriced,
            Worth::OnLoop(_) | Worth::Unlinked(_) => Band::Problem,
        }
    }

    fn number(&self) -> Option<f64> {
        match self {
            Worth::Value(v) => Some(*v),
            Worth::Listed(listed) => listed.price(),
            Worth::Absent | Worth::NotYet(_) | Worth::OnLoop(_) | Worth::Unlinked(_) => None,
        }
    }
}

/// The screen's whole percent: the core's `Observation::PERCENT`.
pub(crate) fn whole(v: f64) -> f64 {
    (v.clamp(0.0, 1.0) * 100.0 + 0.5).floor() / 100.0
}

/// A node of the tree as the list draws it.
#[derive(Debug, Clone, PartialEq)]
struct Line {
    place: Place,
    worth: Worth,
    /// The rule of a todo that is a group, in the core's words; empty for any other node.
    rule: Vec<String>,
}

/// Where a node stands, as the core's tree names it: the root, a group or a todo.
#[derive(Debug, Clone, PartialEq, Eq, FromJson)]
#[serde(tag = "type", content = "v")]
enum Place {
    All,
    /// The top of a list in sections that has no one root.
    Sections,
    /// The root of a store's groups: no row, but the headline of the list.
    Root(String),
    /// The todos that no group of the root reaches.
    Unattached,
    Band(Band),
    Todo(String),
    /// A situation: a todo's place with a level where its price would stand.
    Situation(String),
}

/// Where a value falls, as the core bands it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromJson)]
enum Band {
    Problem,
    Watch,
    Fine,
    Unpriced,
}

impl Band {
    fn of(v: f64) -> Band {
        if v >= 0.7 {
            Band::Fine
        } else if v >= 0.5 {
            Band::Watch
        } else {
            Band::Problem
        }
    }

    fn label(self) -> &'static str {
        match self {
            Band::Problem => "Problem",
            Band::Watch => "Watch",
            Band::Fine => "Fine",
            Band::Unpriced => "Unpriced",
        }
    }
}

fn key(p: &Place) -> String {
    match p {
        Place::All => "all".to_owned(),
        Place::Sections => "sections".to_owned(),
        Place::Root(_) => "root".to_owned(),
        Place::Unattached => "unattached".to_owned(),
        Place::Band(b) => format!("b:{}", b.label()),
        Place::Todo(t) | Place::Situation(t) => format!("t:{t}"),
    }
}

fn label(p: &Place) -> String {
    match p {
        Place::All | Place::Sections => "Everything".to_owned(),
        Place::Root(_) => "Overall".to_owned(),
        Place::Unattached => "Moves no situation".to_owned(),
        Place::Band(b) => b.label().to_owned(),
        Place::Todo(t) | Place::Situation(t) => t.clone(),
    }
}

/// "measured" on a level the measuring job wrote, with its reason (the reading, its window and its
/// anchors) and its time as the title.
fn measured_chip(e: &Entry) -> Option<Node<Msg>> {
    let level = (e.authored.as_ref()).filter(|a| a.actor == suzatary_plan::measured::ACTOR)?;
    let title = format!("{} ({})", level.rationale.join(" "), level.at);
    Some(view! { Span "chip" {Title => title} ["measured"] })
}

/// A group's rule under its line: a line for each member the rule calls out. The first line of
/// `Group::rule` lists every member by id, and the heading already stands over them.
fn rule_lines(lines: &[String], depth: usize) -> Node<Msg> {
    view! { Div "rowrule" {Data("depth") => depth.to_string()} [
        lines.iter().skip(1).map(|l| view! { P [l.as_str()] }).collect::<Vec<_>>(),
    ] }
}

fn todo_of(p: &Place) -> Option<&str> {
    match p {
        Place::Todo(t) | Place::Situation(t) => Some(t.as_str()),
        Place::All | Place::Sections | Place::Root(_) | Place::Unattached | Place::Band(_) => None,
    }
}

/// A node of the tree as the worker answers it: where it stands, its term and its price.
#[derive(Debug, FromJson)]
struct Grown {
    place: Place,
    term: Opaque,
    priced: Priced,
    rule: Vec<String>,
    children: Vec<Grown>,
}

#[derive(Debug, Clone, PartialEq)]
struct Asked {
    of: Of,
    members: Vec<Placed>,
    by: Grouping,
    /// What the todos wait on: a wait that moves draws the tree again.
    needs: Needs,
}

/// A term's price: its value (`None` for `∅`), or why it does not link (`questions.Priced`).
#[derive(Debug, Clone, PartialEq, FromJson)]
#[serde(tag = "type")]
enum Priced {
    Value { v: Option<f64> },
    Refused { why: String },
}

/// What a reading answers (`questions.Read`, beside the chains held).
#[derive(Debug, FromJson)]
struct ReadAnswered {
    held: BTreeSet<String>,
    read: ReadAnswer,
}

#[derive(Debug, FromJson)]
#[serde(tag = "type")]
enum ReadAnswer {
    Read {
        reading: Opaque,
        specs: BTreeMap<String, Vec<Opaque>>,
        functions: BTreeMap<String, Opaque>,
    },
    Unheld,
}

/// The reading of the objects the tab holds.
#[derive(Debug, Clone, PartialEq)]
struct Read {
    at: String,
    name: Value,
    specs: BTreeMap<String, Vec<Value>>,
    functions: BTreeMap<String, Value>,
    held: BTreeSet<String>,
}

/// What prices the tree: the box's rows at their instant, or a reading the worker keeps.
#[derive(Debug, Clone, PartialEq)]
enum Basis {
    Rows,
    Read(Box<Read>),
}

/// What names a basis, so an answer about one since replaced is dropped.
#[derive(Debug, Clone, PartialEq)]
enum Of {
    Rows(String),
    Read(Value),
}

/// The tree asked of the worker and not answered yet, if any.
#[derive(Debug, Clone, PartialEq)]
enum Wants {
    Nothing,
    Asking(u32, Asked),
}

/// The last tree the worker answered.
#[derive(Debug, Clone)]
enum Drawn {
    Unpriced,
    /// The tree, the instant of the reading that priced it, and the question it answers.
    Tree(Tree<Line>, PricedBy, Box<Asked>),
}

/// What priced a tree: the box's rows, or the tab's reading of its replica at an instant.
#[derive(Debug, Clone, PartialEq, Eq)]
enum PricedBy {
    Rows,
    Read(String),
}

/// What a fold of the list is about: a place the viewer folded or unfolded, or the one todo
/// opened in place.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum FoldKey {
    /// A group, or a line with lines below it, by its place.
    Place(String),
    Row(String),
}

/// How many folds the viewer can set at once on one list.
const FOLDS: usize = 1024;

/// The box's word on today's briefing and on setup: unknown until it answers.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Today {
    Unknown,
    None,
    Briefed(String),
}

impl Today {
    /// Today's briefing is there when the day has a brief or a saved file, the two things the
    /// box serves for a day.
    fn of(day: String, p: &BriefingsPayload) -> Self {
        if p.briefs.iter().any(|b| b.date == day) || p.briefings.iter().any(|b| b.date == day) {
            Self::Briefed(day)
        } else {
            Self::None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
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
    Price,
    Whole,
}

#[derive(Debug, Clone)]
struct Sheet {
    body: Markup,
    price: Pricing,
    rationale: String,
    parent: Option<Parent>,
    said: Option<(About, String)>,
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
            price: Pricing::default(),
            rationale: String::new(),
            parent: None,
            said: None,
        }
    }

    fn read(&self) -> Result<Option<Price>, (About, String)> {
        if self.body.text.trim().is_empty() {
            Err((About::Body, "Say what the todo is.".to_owned()))
        } else {
            self.price
                .read()
                .map_err(|words| (About::Price, words.to_owned()))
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

#[derive(Debug, Clone)]
pub struct Model {
    context: Context,
    chain: String,
    title: String,
    now: i64,
    fold: Option<Folded>,
    /// The box's last prices, kept for each fold that arrives after them.
    prices: Prices,
    unsent: Unsents,
    taps: Taps,
    /// The todos this tab added: a card holding one stays open until the viewer folds it.
    added: BTreeSet<String>,
    waiting: usize,
    route: Route,
    shared: String,
    filter: Filter,
    by: Grouping,
    folds: Folds<FoldKey, FOLDS>,
    lift: Fold,
    inset: Inset,
    last: String,
    today: Today,
    setup: Setup,
    find: Fold,
    basis: Basis,
    grown: Drawn,
    wants: Wants,
    /// The tree ask a person's own step made, while it is out: only its answer, or a step of theirs, asks again.
    mine: Option<u32>,
    /// The registers this tab keeps that were read back since the page opened.
    restored: BTreeSet<Kept>,
    adding: Adding,
    asked: u32,
    problem: Option<String>,
    cursor: String,
    sheet: Sheet,
}

#[derive(Debug, Clone)]
pub enum SheetMsg {
    Handle,
    Body(String),
    /// The group the todo joins; `""` clears it.
    Group(String),
    Price(PriceMsg),
    Rationale(String),
    Unparent,
    Add,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Host(Box<Input<Hold, Ask, Listen>>),
    /// A card's or a line's fold, by its key, and whether it opens.
    Fold(String, Fold),
    Tap(String, String),
    Find,
    By(Grouping),
    Narrow(Narrow),
    Act(String, Verb),
    Undo(String, Verb),
    Under(String),
    Sheet(SheetMsg),
    Retry,
}

#[derive(Debug, Clone)]
pub enum Narrow {
    Query(String),
    States(States),
    Attention,
    Waiting,
    Dated,
    Section(Choice),
    Kind(Choice),
}

impl Narrow {
    fn of(self, f: &Filter) -> Filter {
        let f = f.clone();
        match self {
            Narrow::Query(query) => Filter { query, ..f },
            Narrow::States(states) => Filter { states, ..f },
            Narrow::Attention => Filter {
                attention: !f.attention,
                ..f
            },
            Narrow::Waiting => Filter {
                waiting: !f.waiting,
                ..f
            },
            Narrow::Dated => Filter {
                dated: !f.dated,
                ..f
            },
            Narrow::Section(section) => Filter { section, ..f },
            Narrow::Kind(kind) => Filter { kind, ..f },
        }
    }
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
            added: BTreeSet::new(),
            waiting: 0,
            route: Route::default(),
            shared: String::new(),
            filter: Filter::default(),
            by: Grouping::Groups,
            folds: Folds::new(),
            lift: Fold::Shut,
            inset: Inset::NONE,
            last: String::new(),
            today: Today::Unknown,
            setup: Setup::Unknown,
            find: Fold::Shut,
            basis: Basis::Rows,
            grown: Drawn::Unpriced,
            wants: Wants::Nothing,
            mine: None,
            restored: BTreeSet::new(),
            adding: Adding::Typing,
            asked: 0,
            problem: None,
            cursor: String::new(),
            sheet: Sheet::blank(),
        }
    }

    fn listening(&self) -> Listening<Hold, Ask, Listen> {
        [
            watch(Hold::Fold, Local::Fold),
            watch(Hold::Unsent, Local::Unsent),
            watch(Hold::Waiting, Local::Waiting),
            watch(Hold::Route, Local::Route),
            watch(Hold::Inset, Local::Inset),
            hold(Hold::Briefings, Question::Briefings.path()),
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
            Kept::Filter => ("todos.filter".to_owned(), true),
            Kept::By => ("todos.by".to_owned(), true),
            Kept::Folds => (format!("todos.folds/{}", self.chain), true),
            Kept::Opened => (format!("todos.opened/{}", self.chain), false),
            Kept::Sheet => (format!("todos.sheet/{}", self.chain), false),
            Kept::Group => ("todos.group".to_owned(), true),
            Kept::Draft => (format!("todos.draft/{}", self.chain), false),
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
        Effect::Other(AppEffect::Keep { register, value })
    }

    fn writes(&self) -> bool {
        self.context.gate == Gate::Writes
    }

    fn entries(&self) -> &[Entry] {
        self.fold.as_ref().map_or(&[][..], |f| f.entries.as_slice())
    }

    /// Whether an open todo of the chain has a need that is open.
    fn waits(&self, todo: &str) -> bool {
        self.fold
            .as_ref()
            .is_some_and(|f| f.needs(&self.chain).waits(todo))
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

    fn of(&self) -> Of {
        match &self.basis {
            Basis::Rows => Of::Rows(self.fold.as_ref().map(|f| f.at.clone()).unwrap_or_default()),
            Basis::Read(r) => Of::Read(r.name.clone()),
        }
    }

    /// The rows with content that are not decisions and pass the filter.
    fn members(&self) -> Vec<Placed> {
        let now = self.at_ms();
        self.entries()
            .iter()
            .filter(|e| self.filter.takes(e, now))
            .filter_map(|e| {
                let a = e.authored.as_ref().filter(|a| kind(a) != "decision")?;
                let specs = match &self.basis {
                    Basis::Read(r) => r.specs.get(&e.todo).cloned().unwrap_or_default(),
                    Basis::Rows => a.spec.iter().map(|spec| spec.0.clone()).collect(),
                };
                Some(Placed {
                    todo: e.todo.clone(),
                    title: headline(e),
                    kind: kind(a).to_owned(),
                    worth: match Standing::of_entry(e) {
                        Standing::Value(v) => PlacedWorth::Value { v: Some(v) },
                        Standing::Absent | Standing::NotYet(_) => PlacedWorth::Value { v: None },
                        Standing::OnLoop(_) => PlacedWorth::OnLoop,
                        Standing::Unlinked(_) => PlacedWorth::Unlinked,
                    },
                    specs,
                    moves: e.moves.clone(),
                })
            })
            .collect()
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
                    (Some(Goes::List | Goes::Stays) | None, EntryState::Cancelled) => "cancelled",
                    (
                        Some(Goes::List | Goes::Stays) | None,
                        EntryState::Completed | EntryState::Open,
                    ) => "done",
                };
                let act = match (way, tap.map(|t| t.acting)) {
                    (pile::Way::Going, Some(Acting::Verb(v))) if v.undoable() => {
                        Some(("Undo", Msg::Undo(e.todo.clone(), v)))
                    }
                    // The tap is retired once a reading shows the act; the row says what it was.
                    (pile::Way::Going, None) => match e.state {
                        EntryState::Completed => {
                            Some(("Undo", Msg::Undo(e.todo.clone(), Verb::Done)))
                        }
                        EntryState::Cancelled => {
                            Some(("Undo", Msg::Undo(e.todo.clone(), Verb::Cancel)))
                        }
                        EntryState::Open => None,
                    },
                    (pile::Way::Done { .. }, _) if !is_open(e) => {
                        Some(("Reopen", Msg::Act(e.todo.clone(), Verb::Reopen)))
                    }
                    (pile::Way::Going | pile::Way::Done { .. }, Some(_))
                    | (pile::Way::Done { .. }, None)
                    | (pile::Way::Held { .. }, _) => None,
                };
                Some(Item {
                    key: e.todo.clone(),
                    title: headline(e),
                    said,
                    source: None,
                    way,
                    act: act.filter(|_| self.writes()),
                })
            })
            .collect();
        items.sort_by_key(|i| i.way.rank());
        items
    }

    fn question(&self) -> Asked {
        Asked {
            of: self.of(),
            members: self.members(),
            by: self.by,
            needs: self
                .fold
                .as_ref()
                .map(|f| f.needs(&self.chain).clone())
                .unwrap_or_default(),
        }
    }

    fn worth(&self, priced: Priced, term: &Value) -> Worth {
        match priced {
            Priced::Value { v: Some(v) } => Worth::Value(whole(v)),
            Priced::Value { v: None } => match &self.basis {
                Basis::Read(r) => unheld(term, &r.functions, &r.held, &mut BTreeSet::new())
                    .map_or(Worth::Absent, Worth::NotYet),
                Basis::Rows => Worth::Absent,
            },
            Priced::Refused { why } => Worth::Unlinked(why),
        }
    }

    /// The worker's tree as the list draws it: each node's worth, children ascending. A todo's
    /// line is its row's loop where it is on one, since its term `Ref(todo)` reads the loop as `∅`.
    fn lines(&self, g: Grown, needs: &Needs) -> Tree<Line> {
        let on_loop = todo_of(&g.place)
            .and_then(|todo| self.entry(todo))
            .and_then(|e| e.on_loop.as_ref());
        // A situation has a level and no price, so no wait raises it.
        let listed = match &g.place {
            Place::Todo(todo) => needs.listed(todo).cloned(),
            Place::All
            | Place::Sections
            | Place::Root(_)
            | Place::Unattached
            | Place::Band(_)
            | Place::Situation(_) => None,
        };
        let worth = match (listed, on_loop) {
            (Some(listed), _) => Worth::Listed(listed),
            (None, Some(on_loop)) => Worth::OnLoop(on_loop.text.clone()),
            (None, None) => self.worth(g.priced, &g.term),
        };
        let mut children: Vec<Tree<Line>> = g
            .children
            .into_iter()
            .map(|c| self.lines(c, needs))
            .collect();
        // The sections stand in the order of the root's edges, which the owner sets.
        if !matches!(g.place, Place::Root(_) | Place::Sections) {
            children.sort_by(|a, b| a.node.worth.by_urgency(&b.node.worth));
        }
        Tree {
            node: Line {
                place: g.place,
                worth,
                rule: g.rule,
            },
            children,
        }
    }

    /// The tree asked of the worker when what it answers moved.
    fn regrow(&mut self) -> Vec<Fx> {
        if self.fold.is_none() {
            return Vec::new();
        }
        let q = self.question();
        // The tree drawn answers the question again, so an ask still out for another is stale.
        if matches!(&self.grown, Drawn::Tree(_, _, d) if **d == q) {
            self.wants = Wants::Nothing;
            return Vec::new();
        }
        if matches!(&self.wants, Wants::Asking(_, a) if *a == q) {
            return Vec::new();
        }
        let n = self.asked.wrapping_add(1);
        self.asked = n;
        let question = Core::Tree {
            basis: self.basis_question(),
            members: q.members.clone(),
            by: q.by.key().to_owned(),
        };
        self.wants = Wants::Asking(n, q);
        vec![Effect::Other(AppEffect::Core {
            ask: Ask::Tree { n },
            question,
        })]
    }

    fn basis_question(&self) -> crate::runtime::Basis {
        match &self.basis {
            Basis::Read(r) => crate::runtime::Basis::Fold {
                reading: r.name.clone(),
            },
            Basis::Rows => crate::runtime::Basis::Rows {
                at: self.fold.as_ref().map(|f| f.at.clone()).unwrap_or_default(),
                functions: self
                    .entries()
                    .iter()
                    .filter_map(|e| {
                        let t = match e.value? {
                            Fulfillment::Number(v) => json!({"kind": "flat", "value": v}),
                            Fulfillment::Absent(_) => json!({"kind": "absent"}),
                        };
                        Some((e.todo.clone(), t))
                    })
                    .collect(),
            },
        }
    }

    /// A card holding a todo this tab added stays open, unless the viewer set it.
    fn shown_folds(&self) -> Folds<FoldKey, FOLDS> {
        let mut out = Folds::new();
        if let Drawn::Tree(t, ..) = &self.grown {
            let added = |t: &Tree<Line>| {
                t.nodes()
                    .iter()
                    .any(|n| todo_of(&n.place).is_some_and(|id| self.added.contains(id)))
            };
            for t in std::iter::once(t).chain(&t.children).filter(|t| added(t)) {
                out.set(FoldKey::Place(key(&t.node.place)), Fold::Open).ok();
            }
        }
        for (k, fold) in self.folds.set_ones() {
            out.set(k, fold).ok();
        }
        out
    }

    fn places(&self) -> BTreeMap<String, bool> {
        self.folds
            .set_ones()
            .into_iter()
            .filter_map(|(k, fold)| match k {
                FoldKey::Place(place) => Some((place, fold == Fold::Open)),
                FoldKey::Row(_) => None,
            })
            .collect()
    }

    /// The todo opened in place, if any.
    fn opened(&self) -> Option<String> {
        self.folds
            .set_ones()
            .into_iter()
            .find_map(|(k, fold)| match (k, fold) {
                (FoldKey::Row(id), Fold::Open) => Some(id),
                (FoldKey::Row(_), Fold::Shut) | (FoldKey::Place(_), _) => None,
            })
    }

    /// The folds the viewer set stand for the todos the list holds now.
    fn follow_folds(&mut self) {
        let Some(fold) = &self.fold else {
            return;
        };
        let held: BTreeSet<String> = fold.entries.iter().map(|e| e.todo.clone()).collect();
        let on = |todo: &str| held.contains(todo);
        self.keep_folds(|k| match k {
            FoldKey::Place(place) => place.strip_prefix("t:").is_none_or(on),
            FoldKey::Row(id) => on(id),
        });
    }

    /// Only the folds `keep` accepts stay set.
    fn keep_folds(&mut self, keep: impl Fn(&FoldKey) -> bool) {
        let kept: Vec<FoldKey> = self.folds.set_ones().into_keys().filter(keep).collect();
        self.folds.follow(kept);
    }

    /// Only `to` opened in place, or none.
    fn rows_to(&mut self, to: Option<&str>) {
        self.keep_folds(|k| matches!(k, FoldKey::Place(_)));
        if let Some(id) = to {
            self.folds.set(FoldKey::Row(id.to_owned()), Fold::Open).ok();
        }
    }

    /// `rows_to`, kept in this tab.
    /// An opened row brings its acts into sight, as far as the bars allow and no further.
    fn open_row(&mut self, to: Option<String>) -> Vec<Fx> {
        self.rows_to(to.as_deref());
        let brought = to.as_deref().map(|id| Effect::Focus {
            field: acts_field(id),
        });
        let kept = self.keep(Kept::Opened, json!(to.unwrap_or_default()));
        std::iter::once(kept).chain(brought).collect()
    }

    fn listed(&self) -> Option<Tree<Line>> {
        let Drawn::Tree(root, ..) = &self.grown else {
            return None;
        };
        let piled = |todo: &str| self.entry(todo).is_some_and(|e| self.in_pile(e));
        Some(Tree {
            node: root.node.clone(),
            children: root
                .children
                .iter()
                .flat_map(|c| without(c, &piled))
                .collect(),
        })
    }

    fn cards<'a>(&self, root: &'a Tree<Line>) -> Vec<Card<'a>> {
        let folds = self.shown_folds();
        match self.by {
            Grouping::Flat if root.children.is_empty() => Vec::new(),
            Grouping::Flat => vec![flat(&folds, root)],
            Grouping::Groups => root
                .children
                .iter()
                .filter(|t| self.filter.section.shows(&t.node.place))
                .map(|t| card(&folds, t))
                .collect(),
            Grouping::Urgency => root.children.iter().map(|t| card(&folds, t)).collect(),
        }
    }

    /// Where the cursor can stand: each card's head, then its lines.
    fn stops(&self) -> Vec<Stop> {
        let listed = self.listed();
        listed
            .iter()
            .flat_map(|root| self.cards(root))
            .flat_map(|c| {
                let head = match c.face {
                    Face::Folded | Face::Unfolded => Some(Stop {
                        key: c.key.clone(),
                        at: At::Card(c.key.clone(), c.face == Face::Unfolded),
                    }),
                    Face::Headless => None,
                };
                head.into_iter().chain(c.lines.into_iter().map(|l| Stop {
                    key: l.key.clone(),
                    at: At::Line(l),
                }))
            })
            .collect()
    }

    /// The keys the page answers now: Escape only while it has a row or a cursor to close.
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
        if self.opened().is_some() || !self.cursor.is_empty() {
            keys.insert(KeyKind::Escape);
        }
        keys
    }

    fn update(&mut self, msg: Msg) -> Vec<Fx> {
        let theirs = matches!(msg, Msg::Host(_));
        let mut out = self.step(msg);
        // A reading that moves the question while the person's own ask is out waits for its answer: a new ask made
        // here would be no cause of the person's, and its answer would be held behind the updates line.
        if theirs && matches!(self.wants, Wants::Asking(n, _) if self.mine == Some(n)) {
            return out;
        }
        let asked = self.regrow();
        if !theirs {
            self.mine = match &self.wants {
                Wants::Asking(n, _) if !asked.is_empty() => Some(*n),
                Wants::Asking(_, _) | Wants::Nothing => self.mine,
            };
        }
        out.extend(asked);
        out
    }

    fn step(&mut self, msg: Msg) -> Vec<Fx> {
        match msg {
            Msg::Host(input) => self.heard(*input),
            Msg::Fold(k, want) => {
                self.folds.set(FoldKey::Place(k), want).ok();
                vec![self.keep(Kept::Folds, json!(self.places()))]
            }
            Msg::Tap(todo, at) => {
                self.cursor = at;
                if self.context.opens == Opens::Beside {
                    return vec![Effect::Go {
                        href: To::Todo(&todo).href(),
                    }];
                }
                let to = (self.opened().as_ref() != Some(&todo)).then_some(todo);
                self.open_row(to)
            }
            Msg::Find => {
                self.find = self.find.flip();
                Vec::new()
            }
            Msg::By(by) => {
                self.by = by;
                vec![self.keep(Kept::By, json!(by))]
            }
            Msg::Narrow(n) => {
                self.filter = n.of(&self.filter);
                vec![self.keep(Kept::Filter, self.filter.print())]
            }
            Msg::Act(todo, verb) => self.press(&todo, verb),
            Msg::Undo(todo, of) => self.act(&todo, Acting::Undo(of)),
            Msg::Under(todo) => {
                let title = self.entry(&todo).map_or_else(|| todo.clone(), headline);
                self.sheet.parent = Some(Parent { todo, title });
                // The field draws what it was opened on, so a new editor opens on what is typed.
                self.sheet.body.reset(self.sheet.body.text.clone());
                let mut out = self.raise();
                out.push(self.draft());
                out
            }
            Msg::Sheet(m) => self.sheeted(m),
            Msg::Retry => self.retry(),
        }
    }

    /// The sheet up, its group the section the list is narrowed to or the last one used.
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

    /// The group a new todo starts in, never one that is no longer a group.
    fn preselect(&self) -> Option<Parent> {
        let narrowed = match &self.filter.section {
            Choice::Is(group) => group.clone(),
            Choice::Any => String::new(),
        };
        [narrowed, self.last.clone()]
            .into_iter()
            .find(|group| self.holds_group(group))
            .map(|todo| self.parent_of(todo))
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
            SheetMsg::Body(_) | SheetMsg::Group(_) | SheetMsg::Rationale(_) | SheetMsg::Unparent
        );
        let mut out = self.sheet_step(m);
        if typed {
            out.push(self.draft());
        }
        out
    }

    fn draft(&self) -> Fx {
        self.keep(
            Kept::Draft,
            json!({"body": self.sheet.body.text, "group": self.sheet.parent.as_ref().map(|p| p.todo.as_str()), "rationale": self.sheet.rationale}),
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
                self.sheet.parent = (!g.is_empty()).then(|| self.parent_of(g));
                Vec::new()
            }
            SheetMsg::Price(p) => {
                self.sheet.price.update(p);
                Vec::new()
            }
            SheetMsg::Rationale(r) => {
                self.sheet.rationale = r;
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
                self.sheet.said = Some((about, why.clone()));
                vec![alert(why)]
            }
            Ok(price) => {
                let todo = NewTodo {
                    fields: TodoFields {
                        body: body.to_owned(),
                        rationale: s.rationale.trim().to_owned(),
                        kind: "todo".to_owned(),
                        category: String::new(),
                        price,
                        detail: String::new(),
                        waiting_on: String::new(),
                    },
                    id: None,
                    parent: s.parent.as_ref().map(|p| p.todo.clone()),
                };
                self.sheet.said = None;
                self.adding = Adding::Writing;
                vec![Effect::Other(AppEffect::Act {
                    ask: Ask::Added,
                    act: Act::Add {
                        chain: self.chain.clone(),
                        todo: Box::new(todo),
                    },
                    secret: runtime::Secret::None,
                })]
            }
        }
    }

    fn act(&mut self, todo: &str, acting: Acting) -> Vec<Fx> {
        if !self.writes() {
            return Vec::new();
        }
        let title = self.entry(todo).map_or_else(|| todo.to_owned(), headline);
        self.taps
            .take(todo, acting, &title, self.at_ms(), &self.unsent);
        vec![parts::Asked::begin(
            &self.chain,
            todo,
            acting,
            title,
            Ask::Act,
        )]
    }

    /// An act of the panel or a key: the todo's own check that it still applies.
    fn press(&mut self, todo: &str, verb: Verb) -> Vec<Fx> {
        let Some(e) = self.entry(todo) else {
            return Vec::new();
        };
        let applies = self.writes() && applicable(e).contains(&verb);
        let title = headline(e);
        let effects = press(&self.chain, e, self.context.gate, verb, Ask::Act);
        if applies {
            self.taps
                .take(todo, Acting::Verb(verb), &title, self.at_ms(), &self.unsent);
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
            } => match prodrome_json::from_str::<Keyed>(&frame) {
                Ok(k) => self.key(k),
                Err(_) => Vec::new(),
            },
            Input::Opened { ask: Listen::Keys } | Input::Lost { ask: Listen::Keys } => Vec::new(),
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
            Kept::Filter => self.filter = Filter::of(v),
            Kept::By => self.by = opaque::typed(v).unwrap_or(Grouping::Groups),
            Kept::Folds => {
                for (k, v) in opaque::typed::<BTreeMap<String, Opaque>>(v).unwrap_or_default() {
                    if let Some(open) = v.as_bool() {
                        self.folds.set(FoldKey::Place(k), Fold::of_open(open)).ok();
                    }
                }
            }
            Kept::Opened => {
                let id = v.as_str().unwrap_or_default();
                self.rows_to((!id.is_empty()).then_some(id));
            }
            Kept::Sheet => self.lift = Fold::of_open(v.as_bool().unwrap_or_default()),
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
                    self.sheet.rationale = word("rationale");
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
                        self.follow_folds();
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
            Hold::Waiting => {
                self.waiting = match read::<Option<suzatary_api::wire::WaitingPayload>>(reading) {
                    Reading::Val { v: Some(v) } => v.count,
                    Reading::Val { v: None } | Reading::Loading | Reading::Error { .. } => 0,
                };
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
            Hold::Briefings => {
                let today = day_ms(&self.context.offsets, self.now).to_string();
                self.today = match read::<BriefingsPayload>(reading) {
                    Reading::Val { v } => Today::of(today, &v),
                    Reading::Error { .. } => Today::None,
                    Reading::Loading => Today::Unknown,
                };
                Vec::new()
            }
            Hold::Prices => {
                if let Reading::Val { v } = read::<PricesPayload>(reading) {
                    self.prices.heard(v);
                    self.fold = self.fold.take().map(|fold| self.prices.on(fold));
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

    /// The reading asked again of the fold that moved; so are the prices, once the box has sent
    /// any, since a todo's price moves with the fold.
    fn reread(&self) -> Vec<Fx> {
        self.fold
            .as_ref()
            .map(|f| {
                Effect::Other(AppEffect::Core {
                    ask: Ask::Reading { at: f.at.clone() },
                    question: Core::Reading {
                        chain: self.chain.clone(),
                        at: f.at.clone(),
                    },
                })
            })
            .into_iter()
            .chain(self.prices.again(&self.chain))
            .collect()
    }

    /// Where the app went: the todo beside the list, marked as its selected row, or text shared
    /// into the sheet.
    fn routed(&mut self, r: Route) -> Vec<Fx> {
        let mut out = Vec::new();
        // A share is consumed: its words go into the sheet, and the address back to the list's.
        if r.shared.is_empty() {
            self.shared.clear();
        } else if r.shared != self.shared {
            self.shared.clone_from(&r.shared);
            self.sheet.open_on(r.shared.clone());
            out.extend(self.raise());
            out.push(Effect::Replace {
                href: To::Todos.href(),
            });
        }
        self.route = r;
        out
    }

    fn answered(&mut self, ask: Ask, answer: Answer) -> Vec<Fx> {
        match ask {
            Ask::Reading { at } => self.read_at(&at, answer),
            Ask::Tree { n } => self.tree(n, answer),
            // The fold, or its refusal, arrives through the fold's own watch; the answer only ends the wait.
            Ask::Fold => Vec::new(),
            Ask::Added => match answered::<Added>(answer) {
                Ok(Added { todo }) => self.added(&todo),
                Err(words) => {
                    self.adding = Adding::Typing;
                    self.sheet.said = Some((About::Whole, words.clone()));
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

    /// The tab holds the todo: the sheet goes down and says so.
    fn added(&mut self, todo: &str) -> Vec<Fx> {
        self.adding = Adding::Typing;
        self.added.insert(todo.to_owned());
        let said = match &self.sheet.parent {
            Some(p) => format!("added {todo} under {}", p.todo),
            None => format!("added {todo}"),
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

    fn read_at(&mut self, at: &str, answer: Answer) -> Vec<Fx> {
        if self.fold.as_ref().map(|f| f.at.as_str()) != Some(at) {
            return Vec::new();
        }
        match answered::<ReadAnswered>(answer) {
            Err(e) => self.problem = Some(e),
            Ok(ReadAnswered {
                held,
                read:
                    ReadAnswer::Read {
                        reading,
                        specs,
                        functions,
                    },
            }) => {
                self.basis = Basis::Read(Box::new(Read {
                    at: at.to_owned(),
                    name: reading.0,
                    specs: specs
                        .into_iter()
                        .map(|(todo, terms)| (todo, terms.into_iter().map(|t| t.0).collect()))
                        .collect(),
                    functions: functions.into_iter().map(|(name, f)| (name, f.0)).collect(),
                    held,
                }));
                self.problem = None;
            }
            Ok(ReadAnswered {
                read: ReadAnswer::Unheld,
                ..
            }) => {}
        }
        Vec::new()
    }

    /// The tree asked as `n`; an answer to a replaced ask is dropped, a failed one keeps the last.
    fn tree(&mut self, n: u32, answer: Answer) -> Vec<Fx> {
        let Wants::Asking(asked, q) = std::mem::replace(&mut self.wants, Wants::Nothing) else {
            return Vec::new();
        };
        if asked != n {
            self.wants = Wants::Asking(asked, q);
            return Vec::new();
        }
        if q.of != self.of() {
            return Vec::new();
        }
        match answered::<Grown>(answer) {
            Ok(g) => {
                let priced = match &self.basis {
                    Basis::Read(r) => PricedBy::Read(r.at.clone()),
                    Basis::Rows => PricedBy::Rows,
                };
                self.grown = Drawn::Tree(self.lines(g, &q.needs), priced, Box::new(q));
            }
            Err(why) => self.problem = Some(why),
        }
        Vec::new()
    }

    /// `l`, Enter: unfold, then open in place (beside, where the todo would stand beside the
    /// list), then go to the todo.
    fn open_at(&mut self, at: Option<&At>) -> Vec<Fx> {
        match at {
            Some(At::Card(k, false)) => self.step(Msg::Fold(k.clone(), Fold::Open)),
            Some(At::Line(l)) => {
                let folds = self.shown_folds();
                let fk = key(&l.place);
                let id = todo_of(&l.place).unwrap_or_default().to_owned();
                if l.below && !is_open_at(&folds, &fk, &l.worth) {
                    self.step(Msg::Fold(fk, Fold::Open))
                } else if self.context.opens == Opens::Beside
                    || self.opened().as_deref() == Some(id.as_str())
                {
                    vec![Effect::Go {
                        href: To::Todo(&id).href(),
                    }]
                } else {
                    self.open_row(Some(id))
                }
            }
            Some(At::Card(_, true)) | None => Vec::new(),
        }
    }

    /// `h`: close what is open in place, then fold, then climb to the parent.
    fn close_at(&mut self, at: Option<&At>) -> Vec<Fx> {
        match at {
            Some(At::Card(k, true)) => self.step(Msg::Fold(k.clone(), Fold::Shut)),
            Some(At::Line(l)) => {
                let folds = self.shown_folds();
                let fk = key(&l.place);
                let id = todo_of(&l.place).unwrap_or_default().to_owned();
                if self.opened().as_deref() == Some(id.as_str()) {
                    self.open_row(None)
                } else if l.below && is_open_at(&folds, &fk, &l.worth) {
                    self.step(Msg::Fold(fk, Fold::Shut))
                } else {
                    let parent = l.parent.clone();
                    self.cursor_to(parent)
                }
            }
            Some(At::Card(_, false)) | None => Vec::new(),
        }
    }

    fn cursor_to(&mut self, k: String) -> Vec<Fx> {
        self.cursor.clone_from(&k);
        vec![Effect::Focus { field: k }]
    }

    fn key(&mut self, k: Keyed) -> Vec<Fx> {
        let stops: Vec<(String, At)> = self.stops().into_iter().map(|s| (s.key, s.at)).collect();
        let here = stops.iter().position(|(k, _)| *k == self.cursor);
        let todo_here = here.and_then(|i| match &stops[i].1 {
            At::Line(l) => todo_of(&l.place).map(str::to_owned),
            At::Card(..) => None,
        });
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
            Keyed::Open => self.open_at(here.map(|i| &stops[i].1)),
            Keyed::Close => self.close_at(here.map(|i| &stops[i].1)),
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
                self.press(&todo, verb)
            }
            Keyed::Undo => todo_here
                .map(|t| self.act(&t, Acting::UndoLast))
                .unwrap_or_default(),
            Keyed::Redo => todo_here
                .map(|t| self.act(&t, Acting::Redo))
                .unwrap_or_default(),
            Keyed::Search => {
                self.find = Fold::Open;
                vec![Effect::Focus {
                    field: "search".to_owned(),
                }]
            }
            Keyed::Add => self.raise(),
            Keyed::Escape => {
                if self.opened().is_some() {
                    self.open_row(None)
                } else {
                    self.cursor.clear();
                    Vec::new()
                }
            }
        }
    }
}

struct Card<'a> {
    key: String,
    tree: &'a Tree<Line>,
    face: Face,
    lines: Vec<Shown>,
}

/// A group has a head that folds; a flat list's rows stand with no head.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Face {
    Folded,
    Unfolded,
    Headless,
}

#[derive(Debug, Clone)]
struct Shown {
    place: Place,
    worth: Worth,
    rule: Vec<String>,
    depth: usize,
    key: String,
    parent: String,
    below: bool,
    count: usize,
}

struct Stop {
    key: String,
    at: At,
}

enum At {
    Card(String, bool),
    Line(Shown),
}

fn card<'a>(folds: &Folds<FoldKey, FOLDS>, t: &'a Tree<Line>) -> Card<'a> {
    let k = key(&t.node.place);
    let open = is_open_at(folds, &k, &t.node.worth);
    let mut lines = Vec::new();
    if open {
        visible(folds, &t.children, 0, &k, &mut lines);
    }
    Card {
        key: k,
        tree: t,
        face: if open { Face::Unfolded } else { Face::Folded },
        lines,
    }
}

fn flat<'a>(folds: &Folds<FoldKey, FOLDS>, root: &'a Tree<Line>) -> Card<'a> {
    let k = key(&root.node.place);
    let mut lines = Vec::new();
    visible(folds, &root.children, 0, &k, &mut lines);
    Card {
        key: k,
        tree: root,
        face: Face::Headless,
        lines,
    }
}

/// The first chain a term refers into that the tab does not hold, following its own chain's
/// references through `functions`: what its `∅` waits on.
fn unheld(
    t: &Value,
    functions: &BTreeMap<String, Value>,
    held: &BTreeSet<String>,
    seen: &mut BTreeSet<String>,
) -> Option<String> {
    let field = |k: &str| t.get(k).and_then(Value::as_str);
    match (
        t.get("kind").and_then(Value::as_str),
        field("store"),
        field("todo"),
    ) {
        (Some("refIn"), Some(store), _) if !held.contains(store) => Some(store.to_owned()),
        (Some("ref"), _, Some(todo)) => {
            if !seen.insert(todo.to_owned()) {
                return None;
            }
            functions
                .get(todo)
                .and_then(|f| unheld(f, functions, held, seen))
        }
        _ => children(t).find_map(|c| unheld(c, functions, held, seen)),
    }
}

const PILE: &str = "pile";

/// What stands in `t`'s place once the todos `piled` holds are gone: its children where it is one
/// of them, nothing where a group is left with none, else itself.
fn without(t: &Tree<Line>, piled: &dyn Fn(&str) -> bool) -> Vec<Tree<Line>> {
    let children: Vec<Tree<Line>> = t.children.iter().flat_map(|c| without(c, piled)).collect();
    match todo_of(&t.node.place) {
        Some(todo) if piled(todo) => children,
        Some(_) | None if children.is_empty() && !t.children.is_empty() => Vec::new(),
        Some(_) | None => vec![Tree {
            node: t.node.clone(),
            children,
        }],
    }
}

/// A fold nobody has touched is open exactly when its worth is short of Fine.
fn is_open_at(folds: &Folds<FoldKey, FOLDS>, k: &str, w: &Worth) -> bool {
    let unset = Fold::of_open(matches!(w.band(), Band::Problem | Band::Watch));
    folds.of(&FoldKey::Place(k.to_owned()), unset) == Fold::Open
}

fn todos_in(t: &Tree<Line>) -> BTreeSet<&str> {
    t.nodes().iter().filter_map(|n| todo_of(&n.place)).collect()
}

/// The todos below `t` that are no group: a section's own count leaves out the groups it nests.
fn leaves_in(t: &Tree<Line>) -> BTreeSet<&str> {
    t.nodes()
        .iter()
        .filter(|n| n.rule.is_empty())
        .filter_map(|n| todo_of(&n.place))
        .collect()
}

/// Preorder, below a card, of every line whose ancestors are all open.
fn visible(
    folds: &Folds<FoldKey, FOLDS>,
    kids: &[Tree<Line>],
    depth: usize,
    parent: &str,
    out: &mut Vec<Shown>,
) {
    for k in kids {
        let at = format!("{parent}/{}", key(&k.node.place));
        out.push(Shown {
            place: k.node.place.clone(),
            worth: k.node.worth.clone(),
            rule: k.node.rule.clone(),
            depth,
            key: at.clone(),
            parent: parent.to_owned(),
            below: !k.children.is_empty(),
            count: todos_in(k).len(),
        });
        if !k.children.is_empty() && is_open_at(folds, &key(&k.node.place), &k.node.worth) {
            visible(folds, &k.children, depth + 1, &at, out);
        }
    }
}

fn peek(t: &Tree<Line>) -> Option<&Line> {
    t.nodes()
        .into_iter()
        .filter(|n| todo_of(&n.place).is_some() && n.rule.is_empty())
        .fold(None, |best: Option<&Line>, n| match best {
            Some(b) if b.worth.urgency() <= n.worth.urgency() => Some(b),
            Some(_) | None => Some(n),
        })
}

impl Model {
    fn line(&self, l: &Shown) -> Vec<(String, Node<Msg>)> {
        let id = todo_of(&l.place).unwrap_or_default();
        let e = self.entry(id);
        let folds = self.shown_folds();
        let fk = key(&l.place);
        let open = is_open_at(&folds, &fk, &l.worth);
        let back = e.and_then(|e| match self.placed(e)? {
            pile::Placed::Back(pile::Why::Refused(why) | pile::Why::Unmade(why)) => Some(why),
            pile::Placed::Pile(_) => None,
        });
        let below = l.count.saturating_sub(1);
        let opened = self.opened().as_deref() == Some(id);
        let selected = self.route.selected == id;
        let class = [
            Some("row"),
            (below > 0).then_some("parent"),
            opened.then_some("inplace"),
            selected.then_some("selected"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
        let fold = if l.below {
            let todo = fk.clone();
            view! { Button "rowfold" {Type => "button", AriaExpanded => expanded(open), AriaLabel => format!("{} {id}", if open { "fold" } else { "unfold" })} @click(Msg::Fold(todo, Fold::of_open(!open))) [mark(Mark::Chevron)] }
        } else {
            view! { Span "rowgap" }
        };
        let moved = match &l.worth {
            Worth::Listed(listed) => Some(moving(listed, &|todo| {
                self.entry(todo).map_or_else(|| todo.to_owned(), headline)
            })),
            Worth::Value(_)
            | Worth::Absent
            | Worth::NotYet(_)
            | Worth::OnLoop(_)
            | Worth::Unlinked(_) => None,
        };
        let chips: Vec<Node<Msg>> = [
            match l.place {
                Place::Situation(_) => Some(chip("situation", "")),
                Place::Todo(_) | Place::All | Place::Sections | Place::Root(_) | Place::Unattached | Place::Band(_) => None,
            },
            e.and_then(measured_chip),
            self.waits(id).then(|| chip("waiting", "")),
            e.filter(|e| e.unconfirmed).map(|_| view! { Span "chip prov" {Title => "Not confirmed yet. The list shows its words; open it to read what was written and confirm it."} ["unconfirmed"] }),
            e.filter(|e| !conflicts(e).is_empty()).map(|_| chip("conflict", "prov")),
            back.map(|why| view! { Span "rowrefused" [format!("Not taken by the box: {why}")] }),
        ]
        .into_iter()
        .flatten()
        .collect();
        // The title takes the whole width; what the line moves and its chips stand under it.
        let under =
            (moved.is_some() || !chips.is_empty()).then(|| view! { Span "rowsub" [moved, chips] });
        let main = view! { Button "rowmain" {Type => "button", Data("key") => l.key.clone(), Data("field") => l.key.clone(), AriaExpanded => expanded(opened)} @click(Msg::Tap(id.to_owned(), l.key.clone())) [
            l.worth.mark(),
            view! { Span "rowtext" [title(e, id), under] },
            (below > 0).then(|| view! { Span "rowcount" {Title => format!("{below} below")} [below.to_string()] }),
        ] };
        let row = view! { Div {Class => class, Data("depth") => l.depth.to_string(), Data("todo") => id.to_owned(), Data("key") => l.key.clone(), Data("worth") => l.worth.number().map_or_else(|| "null".to_owned(), |v| v.to_string()), AriaCurrent => selected.then_some("true")} [fold, main] };
        let mut out = vec![(l.key.clone(), row)];
        if l.rule.len() > 1 {
            out.push((format!("{}#rule", l.key), rule_lines(&l.rule, l.depth)));
        }
        if let Some(e) = e.filter(|_| opened) {
            out.push((format!("{}#open", l.key), self.panel(e, l.depth)));
        }
        out
    }

    /// A line opened in place: its percent, what it waits on, then Open, its act, Ask and Add a
    /// subtodo.
    fn panel(&self, e: &Entry, depth: usize) -> Node<Msg> {
        let id = e.todo.as_str();
        let waiting = e
            .authored
            .as_ref()
            .map(|a| a.waiting_on.as_str())
            .filter(|w| !w.is_empty());
        let acts = acts(e, self.context.gate, "capsule tap", |v| {
            Msg::Act(id.to_owned(), v)
        });
        let ask = format!("todo:{}/{id}", self.chain);
        view! { Div "rowopen" {Data("depth") => depth.to_string(), Data("todo") => id.to_owned()} [
            waiting.map(|w| view! { P "waiting" [view! { Span "waitlabel" ["waiting on "] }, view! { Span "waitingtext" [crate::todoparts::preview(w)] }] }),
            view! { Div "rowacts" {Data("field") => acts_field(id)} [
                view! { A "capsule primary tap" {Href => To::Todo(id).href()} ["Open"] },
                acts,
                view! { A "capsule tap" {Href => To::Ask(&ask).href()} ["Ask"] },
                (self.writes() && is_open(e)).then(|| view! { Button "capsule addsub tap" {Type => "button"} @click(Msg::Under(id.to_owned())) ["Add a subtodo"] }),
            ] },
        ] }
    }

    fn card(&self, c: &Card<'_>) -> Node<Msg> {
        let n = &c.tree.node;
        let count = leaves_in(c.tree).len();
        let open = c.face != Face::Folded;
        let id = todo_of(&n.place);
        let rows: Vec<(String, Node<Msg>)> = if open {
            c.lines.iter().flat_map(|l| self.line(l)).collect()
        } else {
            peek(c.tree)
                .map(|p| {
                    let id = todo_of(&p.place).unwrap_or_default();
                    (format!("{}#peek", c.key), view! { Div "peek" {Data("todo") => id.to_owned()} [p.worth.mark(), title(self.entry(id), id)] })
                })
                .into_iter()
                .collect()
        };
        let worth = n
            .worth
            .number()
            .map_or_else(|| "null".to_owned(), |v| v.to_string());
        match c.face {
            Face::Headless => {
                view! { Section "group open" {Data("group") => c.key.clone(), Data("worth") => worth} [
                    view! { Div "grouprows" => rows },
                ] }
            }
            Face::Folded | Face::Unfolded => {
                let said = match id {
                    Some(id) => self.entry(id).map_or_else(|| id.to_owned(), headline),
                    None => label(&n.place),
                };
                let header = Header::drawn(
                    format!("{said}, {count} open"),
                    vec![
                        view! { Span "grouplabel" [match id {
                            Some(id) => title(self.entry(id), id),
                            None => viewtree::node::text(label(&n.place)),
                        }] },
                        n.worth.mark(),
                        view! { Span "groupcount" [format!("{count} open")] },
                    ],
                );
                let mut below: Vec<Node<Msg>> = (n.rule.len() > 1)
                    .then(|| rule_lines(&n.rule, 0))
                    .into_iter()
                    .collect();
                let held_key = format!("e:{}", c.key);
                let held_open =
                    self.folds.of(&FoldKey::Place(held_key.clone()), Fold::Shut) == Fold::Open;
                let noted = id.and_then(|id| {
                    crate::todoparts::reaching(
                        &self.entry(id)?.noted,
                        id,
                        Fold::of_open(held_open),
                        &held_key,
                        Msg::Fold(held_key.clone(), Fold::of_open(!held_open)),
                    )
                });
                below.extend(noted);
                below.push(mark(Mark::Rule));
                below.push(view! { Div "grouprows" => rows });
                let group =
                    Disclosure::new(header, Fold::of_open(open), format!("group-{}", c.key))
                        .with_button([
                            (Data("key"), c.key.clone()),
                            (Data("field"), c.key.clone()),
                        ]);
                let flip = Msg::Fold(c.key.clone(), Fold::of_open(!open));
                let (head, rest) = if open {
                    (group.drawn("groupfold", flip, || below), Vec::new())
                } else {
                    (group.drawn("groupfold", flip, Vec::new), below)
                };
                view! { Section {Class => if open { "group open" } else { "group" }, Data("group") => c.key.clone(), Data("worth") => worth} [head, rest] }
            }
        }
    }

    /// Every value present, in `order` first, then the rest alphabetically.
    fn facet(&self, of: impl Fn(&Entry) -> String, order: &[String]) -> Vec<String> {
        let mut present: Vec<String> = self
            .entries()
            .iter()
            .map(&of)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let rank = |v: &String| order.iter().position(|o| o == v).unwrap_or(order.len());
        present.sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.cmp(b)));
        present
    }

    /// The sections of the drawn list, one chip each, and one for all of them.
    fn section_chips(&self) -> Option<Node<Msg>> {
        let Drawn::Tree(root, _, q) = &self.grown else {
            return None;
        };
        if q.by != Grouping::Groups {
            return None;
        }
        let chip = |c: Choice, label: String| {
            let on = self.filter.section == c;
            view! { Button {Type => "button", Class => if on { "chipbtn on" } else { "chipbtn" }, AriaPressed => if on { "true" } else { "false" }} @click(Msg::Narrow(Narrow::Section(c))) [label] }
        };
        let mut row = vec![chip(Choice::Any, "All".to_owned())];
        row.extend(root.children.iter().filter_map(|t| {
            let group = t.node.place.section()?;
            Some(chip(
                Choice::Is(group.to_owned()),
                match &t.node.place {
                    Place::Todo(todo) | Place::Situation(todo) => {
                        self.entry(todo).map_or_else(|| todo.clone(), headline)
                    }
                    place => label(place),
                },
            ))
        }));
        Some(view! { Div "chiprow" [row] })
    }

    fn finder(&self) -> Node<Msg> {
        let toggle = |label: &str, on: bool, m: Msg| {
            Toggle::view(&(), &Toggle::new(Role::Pressed, label, Switch::from(on)))
                .map(move |Press| m.clone())
        };
        let states = components::Choice::new(
            "state",
            Chosen::Required(self.filter.states),
            [
                (States::Open, "Open"),
                (States::Done, "Done"),
                (States::All, "All"),
            ]
            .map(|(s, label)| (s, label.into())),
        );
        let chips = |values: Vec<String>,
                     any: &str,
                     none: &str,
                     now: &Choice,
                     make: &dyn Fn(Choice) -> Msg| {
            let chip = |c: Choice, label: String| {
                let on = *now == c;
                view! { Button {Type => "button", Class => if on { "chipbtn on" } else { "chipbtn" }, AriaPressed => if on { "true" } else { "false" }} @click(make(c)) [label] }
            };
            let mut row = vec![chip(Choice::Any, any.to_owned())];
            row.extend(values.into_iter().map(|v| {
                let label = if v.is_empty() {
                    none.to_owned()
                } else {
                    v.clone()
                };
                chip(Choice::Is(v), label)
            }));
            view! { Div "chiprow" [row] }
        };
        let kinds = self.facet(
            |e| {
                e.authored
                    .as_ref()
                    .map(|a| kind(a).to_owned())
                    .unwrap_or_default()
            },
            &[],
        );
        let by = components::Choice::new(
            "group by",
            Chosen::Required(self.by),
            GROUPINGS.map(|(g, label)| (g, label.into())),
        );
        view! { Div "finder" {Id => "finder", Hidden => self.find == Fold::Shut} [
            view! { Div "filterbar" [
                view! { Div "searchbox" [
                    form::field(
                        &components::Field::new("search", "Search todos by id or body", form::SEARCH, &self.filter.query).prompt("Search todos"),
                        &self.filter.query,
                        |q| Msg::Narrow(Narrow::Query(q)),
                    ),
                ] },
                view! { Div "filterline" [
                    components::Choice::view(&(), &states).map(|Pick(s)| Msg::Narrow(Narrow::States(s))),
                    toggle("Needs a look", self.filter.attention, Msg::Narrow(Narrow::Attention)),
                    toggle("Waiting", self.filter.waiting, Msg::Narrow(Narrow::Waiting)),
                    toggle("Dated", self.filter.dated, Msg::Narrow(Narrow::Dated)),
                ] },
                view! { Div "facets" [
                    self.section_chips(),
                    (kinds.len() > 1).then(|| chips(kinds, "Any kind", "no kind", &self.filter.kind, &|c| Msg::Narrow(Narrow::Kind(c)))),
                ] },
            ] },
            view! { Div "groupby" [view! { Span "groupbylabel" ["Group by"] }, components::Choice::view(&(), &by).map(|Pick(g)| Msg::By(g))] },
        ] }
    }

    fn head(&self) -> Vec<Node<Msg>> {
        let said = self.filter.narrowing().join(" · ");
        let attention = match &self.grown {
            Drawn::Tree(t, ..) => Some(
                t.nodes()
                    .into_iter()
                    .filter(|n| n.worth.band() == Band::Problem)
                    .filter_map(|n| todo_of(&n.place))
                    .collect::<BTreeSet<_>>()
                    .len(),
            ),
            Drawn::Unpriced => None,
        };
        let overall = match &self.grown {
            Drawn::Tree(t, ..) if matches!(t.node.place, Place::Root(_)) => {
                t.node.worth.number().map(|v| {
                    vec![
                        viewtree::node::text(format!("{} overall", percent(v))),
                        mark(Mark::Diamond),
                    ]
                })
            }
            Drawn::Tree(..) | Drawn::Unpriced => None,
        };
        let needs = attention.map(|n| {
            let m = self.waiting;
            vec![
                viewtree::node::text(if n == 0 {
                    "Nothing needs attention".to_owned()
                } else {
                    format!("{n} {} attention", suzatary_base::spelling::plural(n, "needs", "need"))
                }),
                mark(Mark::Diamond),
                view! { A "inboxlink" {Href => To::Inbox("").href()} [if m == 0 { "nothing waits on you".to_owned() } else { format!("{m} {} on you", suzatary_base::spelling::plural(m, "waits", "wait")) }] },
            ]
        });
        vec![
            view! { Div "titlerow" [
                view! { H1 "pagetitle destination" [self.title.clone()] },
                view! { Button "findbtn" {Type => "button", AriaControls => "finder", AriaExpanded => expanded(self.find == Fold::Open), AriaLabel => if said.is_empty() { "search, filter and group".to_owned() } else { format!("search, filter and group: {said}") }} @click(Msg::Find) [
                    mark(Mark::Search),
                    view! { Span "findsaid" [said.clone()] },
                ] },
            ] },
            view! { P "needs" [overall, needs] },
            self.finder(),
        ]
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
            .map_or_else(String::new, |p| p.todo.clone());
        let by = |a: About| {
            s.said
                .as_ref()
                .filter(|(b, _)| *b == a)
                .map(|(_, w)| w.as_str())
        };
        let subof = view! { P "subof" {Hidden => s.parent.is_none()} [s.parent.as_ref().map(|p| vec![
            viewtree::node::text("A subtodo of "),
            view! { Strong [p.title.as_str()] },
            view! { Button "subofclear" {Type => "button", AriaLabel => "add it as a todo of its own"} @click(Msg::Sheet(SheetMsg::Unparent)) ["×"] },
        ])] };
        let head = view! { Div "pickerhead draftform" [
            subof,
            s.body.view("sheetbody", "draftfield draftbody", "the todo's action line, in Typst markup", 2, |t| Msg::Sheet(SheetMsg::Body(t))),
            form::refusal(by(About::Body)),
            para("meta", "Typst markup: *bold*, _emphasis_, #link(\"https://…\")[text]. The preview is what the list shows."),
            form::chips("Add it to a group", &groups, &chosen, |g| Msg::Sheet(SheetMsg::Group(g))),
            s.price.view().map(|p| Msg::Sheet(SheetMsg::Price(p))),
            form::refusal(by(About::Price)),
            form::compact("sheet-why", "Why this cycle", "why this cycle (optional)", &s.rationale, |r| Msg::Sheet(SheetMsg::Rationale(r))),
            form::refusal(by(About::Whole)),
            crate::chats::readonly(&self.context.reach),
            view! { Button "addbtn" {Type => "button", Disabled => self.adding != Adding::Typing || !self.writes()} @click(Msg::Sheet(SheetMsg::Add)) [mark(Mark::Plus), "Add todo"] },
        ] };
        let open = self.lift == Fold::Open;
        let shown = if open { Share::FULL } else { Share::EMPTY };
        let panel = Panel::new(
            "Add a todo",
            self.lift,
            "addsheetbody",
            shown,
            self.inset,
            Opener::Field(ADD_HANDLE.to_owned()),
        );
        vec![
            view! { Div "picker" [
                view! { Button "pickerhandle" {Type => "button", AriaControls => "addsheet", AriaExpanded => expanded(open), Data("field") => ADD_HANDLE} @click(Msg::Sheet(SheetMsg::Handle)) [
                    view! { Span "addicon" [mark(Mark::Plus)] },
                    view! { Strong ["Add a todo"] },
                    mark(Mark::Chevron),
                ] },
            ] },
            // Drawn in the window's layer, which stands above the page's header and tab bar.
            view! { Div {Class => if open { "addsheet open" } else { "addsheet" }, Id => "addsheet", Data("layer") => "window", Data("sheet") => if open { "Add" } else { "" }, Data("opener") => ADD_HANDLE} [
                slot(panel.drawn(Msg::Sheet(SheetMsg::Handle), || vec![head])),
            ] },
        ]
    }

    /// Why the list is empty has three answers, and they are different news.
    fn nothing(&self) -> &'static str {
        if self.entries().is_empty() {
            "This list has nothing on it yet. Add the first todo with the sheet at the bottom."
        } else if self.filter == Filter::default() {
            "Nothing is open. Everything on this list has been settled."
        } else {
            "Nothing matches. Tap the magnifier to widen the search."
        }
    }

    /// The grouping the drawn tree answers; the pill runs ahead of it.
    fn drawn_by(&self) -> &'static str {
        match &self.grown {
            Drawn::Tree(_, _, q) => q.by.key(),
            Drawn::Unpriced => "",
        }
    }

    fn pile_view(&self) -> Option<Node<Msg>> {
        let open = self.folds.of(&FoldKey::Place(PILE.to_owned()), Fold::Shut);
        pile::drawn(
            &self.context.offsets,
            &self.settled(),
            ("todo", "todos"),
            open,
            Msg::Fold(PILE.to_owned(), open.flip()),
        )
    }

    fn view(&self) -> Node<Msg> {
        let waiting = self.fold.is_none() || matches!(self.grown, Drawn::Unpriced);
        let status = match (&self.problem, waiting) {
            (Some(e), true) => chrome::Status::Failed {
                e: e.clone(),
                retry: Msg::Retry,
            },
            (_, true) => chrome::Status::Waiting,
            (_, false) => chrome::Status::Quiet,
        };
        let c = Chrome {
            class: "todospane",
            width: Width::Column,
            title: String::new(),
            masthead: Masthead::Page,
            back: None,
            legend: None,
            now: Vec::new(),
            shape: Shape::Rows,
        };
        let listed = self.listed();
        let cards = listed
            .iter()
            .flat_map(|root| self.cards(root))
            .collect::<Vec<_>>();
        let tree = view! { Div "tree" {Data("at") => match &self.grown { Drawn::Tree(_, PricedBy::Read(at), _) => at.clone(), Drawn::Tree(_, PricedBy::Rows, _) | Drawn::Unpriced => String::new() }, Data("by") => self.drawn_by()} => cards.iter().map(|c| (c.key.clone(), self.card(c))) };
        // The notices stand in one node ahead of the list, so one answering late never moves the
        // list, which would be drawn anew with its focused cursor.
        let notes: Vec<Node<Msg>> = [
            match &self.setup {
                Setup::Unfinished { done, of } => Some(view! { P "setupunfinished" [view! { A {Href => To::Settings(Section::Top).href()} [format!("Finish setting up · {done} of {of} done"), mark(Mark::Chevron)] }] }),
                Setup::Unknown | Setup::Finished => None,
            },
            match &self.today {
                Today::Briefed(day) => Some(view! { P "todaybriefing" [view! { A {Href => To::Briefing(day).href()} ["Today's briefing", mark(Mark::Chevron)] }] }),
                Today::Unknown | Today::None => None,
            },
            self.problem.as_ref().filter(|_| !waiting).map(|p| para("problem", p.as_str())),
        ]
        .into_iter()
        .flatten()
        .collect();
        let body = vec![
            Some(view! { Div "listnotes" [notes] }),
            Some(tree),
            (!waiting && cards.is_empty()).then(|| empty(self.nothing())),
            self.pile_view(),
            Some(view! { Div "sheetspacer" }),
        ]
        .into_iter()
        .flatten()
        .chain(self.sheet_view())
        .collect();
        let head = view! { Div "listhead" [self.head()] };
        chrome::page_headed(c, head, status, body)
    }
}

impl Program for Todos {
    type Model = Model;
    type Msg = Msg;
    type Effect = Fx;
    type Flags = Flags;
    type Slot = Slot<Hold, Ask, Listen>;
    type Sub = runtime::Sub;
    type Cause = Due;

    fn owes(effect: &Fx) -> Vec<Due> {
        let mut due = runtime::owes(effect);
        if let Effect::Other(AppEffect::Core { ask, .. }) = effect {
            match ask {
                Ask::Reading { at } => due.push(Due::Read(at.clone())),
                Ask::Tree { n } => due.push(Due::Drawn(*n)),
                Ask::Fold | Ask::Added | Ask::Act(_) => {}
            }
        }
        if let Effect::Other(AppEffect::Act {
            act: Act::Add { .. },
            ..
        }) = effect
        {
            due.push(Due::Added);
        }
        due
    }

    fn settles(msg: &Msg) -> Vec<Due> {
        let Msg::Host(input) = msg else {
            return Vec::new();
        };
        match &**input {
            Input::Held { ask, reading, .. } => {
                let reads = match ask {
                    Hold::Fold => crate::held::Reads::Fold,
                    Hold::Unsent => crate::held::Reads::Unsent,
                    Hold::Prices => crate::held::Reads::Prices,
                    Hold::Waiting
                    | Hold::Route
                    | Hold::Inset
                    | Hold::Kept(_)
                    | Hold::Briefings
                    | Hold::Overview => crate::held::Reads::Elsewhere,
                };
                crate::held::settles(reads, reading)
            }
            Input::Answered {
                ask: Ask::Reading { at },
                ..
            } => vec![Due::Read(at.clone())],
            Input::Answered {
                ask: Ask::Tree { n },
                ..
            } => vec![Due::Drawn(*n)],
            Input::Answered {
                ask: Ask::Added, ..
            } => vec![Due::Added],
            Input::Answered {
                ask: Ask::Fold | Ask::Act(_),
                ..
            }
            | Input::Context(_)
            | Input::Heard { .. }
            | Input::Opened { .. }
            | Input::Lost { .. } => Vec::new(),
        }
    }

    fn init(f: Flags) -> (Model, Vec<Fx>) {
        (Model::open(f), Vec::new())
    }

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

/// `aria-expanded` for a header this page draws by hand.
fn expanded(open: bool) -> &'static str {
    if open { "true" } else { "false" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use viewtree::Text;

    #[test]
    fn the_kept_filter_is_parsed_rather_than_trusted() {
        let filter = Filter {
            states: States::All,
            section: Choice::Is("work".to_owned()),
            kind: Choice::Any,
            query: "deed".to_owned(),
            attention: true,
            waiting: true,
            dated: true,
        };
        assert_eq!(Filter::of(&filter.print()), filter);
        assert_eq!(Filter::of(&Filter::default().print()), Filter::default());
        for kept in [
            json!(null),
            json!(""),
            json!([]),
            json!("open"),
            json!(3),
            json!({"state": "sideways"}),
            json!({}),
        ] {
            assert_eq!(Filter::of(&kept), Filter::default(), "{kept}");
        }
        assert_eq!(
            Filter::of(&json!({"state": "all", "query": "work"})),
            Filter {
                states: States::All,
                query: "work".to_owned(),
                ..Filter::default()
            }
        );
    }

    fn writer() -> Model {
        Model::open(Flags {
            context: Context::writer(crate::runtime::Keys::Touch),
            chain: "life".to_owned(),
            served: Vec::new(),
            now: 0,
        })
    }

    #[test]
    fn an_answer_to_a_replaced_ask_draws_nothing() {
        let mut m = writer();
        m.asked = 2;
        m.wants = Wants::Asking(2, m.question());
        let worth = |v: f64| Answer::Done {
            body: Text::printed(
                &json!({"place": {"type": "All"}, "term": {"kind": "flat", "value": v}, "rule": [], "priced": {"type": "Value", "v": v}, "children": []}),
            ),
        };
        m.tree(1, worth(0.88));
        assert!(matches!(m.grown, Drawn::Unpriced));
        m.tree(2, worth(0.66));
        assert!(matches!(&m.grown, Drawn::Tree(t, ..) if t.node.worth == Worth::Value(0.66)));
    }

    #[test]
    fn an_absent_term_waits_on_the_first_chain_not_held_through_its_own_references() {
        let functions: BTreeMap<String, Value> = [
            ("a".to_owned(), json!({"kind": "ref", "todo": "b"})),
            ("b".to_owned(), json!({"kind": "conj", "p": -4.0, "terms": [{"kind": "ref", "todo": "a"}, {"kind": "refIn", "store": "work", "todo": "x"}]})),
        ]
        .into();
        let held = |names: &[&str]| {
            names
                .iter()
                .map(|n| (*n).to_owned())
                .collect::<BTreeSet<_>>()
        };
        let a = json!({"kind": "ref", "todo": "a"});
        assert_eq!(
            unheld(&a, &functions, &held(&["life"]), &mut BTreeSet::new()),
            Some("work".to_owned())
        );
        assert_eq!(
            unheld(
                &a,
                &functions,
                &held(&["life", "work"]),
                &mut BTreeSet::new()
            ),
            None
        );
    }
}
