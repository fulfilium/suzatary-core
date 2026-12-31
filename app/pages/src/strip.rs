//! The strip over every page: the bar's applications, what is so elsewhere, and the ways to a page beside this one.
//! It reads the place and the readings the app holds, and no page tells it anything.

use prodrome_json::FromJson;
use serde::Serialize;
use std::collections::BTreeSet;
use ts_rs::TS;
use viewtree::Attr::Class;
use viewtree::kit::Reading;
use viewtree::{Node, Program, view};

use crate::conversation::talked_in;
use crate::desk::{Beside, Secretary};
use crate::elsewhere::{Elsewhere, Heard, Kind, Thing, Way};
use crate::facts::Facts;
use crate::layers::Sheeted;
use crate::places::Place;
use crate::runtime::{self, AppEffect, Context, Listening, Local, Register};
use crate::waiting::{CHAINS, Readings, Waiting, Watched, Where, open};
use components::layers::Opener;
use components::stack::Named;
use components::topline::{News, Topline};
use components::{Back, Bar, Edge, Fold, Go, Inset, Sheet, button, row};
use prosopon::{Never, Slot, read, watch};

const QUIET: &str = "Up to date";

/// The button that offers an application a pane of its own, and the title of the sheet it opens.
const BESIDE: &str = "Beside…";

/// What the panel says where nothing is elsewhere.
pub(crate) const NOTHING: &str = "Up to date. This device has everything the box has.";

/// The device's register of the failures it has said.
const HEARD: &str = "strip.heard";

#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "StripFlags")]
pub struct Flags {
    pub context: Context,
}

/// The page on screen, as the address names it.
#[derive(Debug, Clone, Default, PartialEq, Eq, FromJson, TS)]
#[ts(rename = "Where")]
pub(crate) struct Route {
    pub(crate) page: PageKind,
    /// A conversation's id, where the page is one.
    pub(crate) conversation: Option<String>,
    /// The card the Inbox has open.
    pub(crate) selected: String,
    /// The text a share handed to the page.
    pub(crate) shared: String,
}

impl Route {
    /// A page of talks, or one with a talk on it.
    fn talks(&self) -> bool {
        matches!(
            self.page,
            PageKind::Secretary
                | PageKind::Conversations
                | PageKind::Conversation
                | PageKind::Aside
                | PageKind::Talk
        ) || self.conversation.is_some()
    }
}

/// The kind of page the address names: `Route`'s `type`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, FromJson, TS)]
#[serde(rename_all = "lowercase")]
pub(crate) enum PageKind {
    #[default]
    Todos,
    Add,
    Todo,
    Typst,
    Inbox,
    Mail,
    Message,
    Thread,
    About,
    Settings,
    Briefings,
    Briefing,
    Calendar,
    Secretary,
    Memory,
    Newtopic,
    Conversations,
    Conversation,
    Aside,
    Talk,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, PartialOrd, Ord, Eq)]
pub enum Hold {
    Rows(Watched),
    Route,
    Answering,
    Heard,
    Shell,
}
viewtree::kinded!(Hold: Rows, Route, Answering, Heard, Shell);

/// What the shell does for the strip. Each is an act the app has outside the strip too.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "StripPress")]
pub(crate) enum Press {
    LetGo { held: String },
    LetGoWith { copy: String },
    Reset { copy: String },
    Reload,
    Dismiss,
}

pub(crate) type Effect = runtime::Effect<Never>;
pub type Input = runtime::Input<Hold, Never>;

#[derive(Clone)]
pub struct Model {
    waiting: Readings,
    route: Route,
    /// Every card a whole reading has named: `None` until the first.
    waited: Option<BTreeSet<String>>,
    /// The cards that began to wait since, less those the person put off.
    asks: BTreeSet<String>,
    /// `None` until this tab has shown a talk.
    answering: Option<Vec<String>>,
    facts: Option<Facts>,
    heard: Option<Heard>,
    elsewhere: Elsewhere,
    panel: Panel,
}

/// `rows` stand in the order the panel opened with, so no row moves under a finger.
#[derive(Clone)]
enum Panel {
    Shut,
    Open {
        rows: Vec<Row>,
        /// The copy whose reset waits for a second word.
        asked: Option<String>,
    },
    /// The sheet of the applications that fit beside the page.
    Beside,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Row {
    Stands(Thing),
    Settled(Thing),
}

impl Row {
    fn thing(&self) -> &Thing {
        match self {
            Row::Stands(t) | Row::Settled(t) => t,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Host(Box<Input>),
    Flip,
    Pressed(Way),
    /// The second word of a reset.
    Reset(String),
    Keep,
    Beside,
}

/// The rows after a change: each keeps its place, one that ended says so, and a new one joins last.
fn joined(rows: &[Row], elsewhere: &Elsewhere) -> Vec<Row> {
    let known: BTreeSet<&str> = rows.iter().map(|r| r.thing().key.as_str()).collect();
    let stood = rows.iter().map(|r| {
        let old = r.thing();
        elsewhere
            .rows()
            .find(|t| t.key == old.key)
            .map_or_else(|| Row::Settled(old.clone()), |t| Row::Stands(t.clone()))
    });
    let new = elsewhere
        .rows()
        .filter(|t| !known.contains(t.key.as_str()))
        .map(|t| Row::Stands(t.clone()));
    stood.chain(new).collect()
}

/// Its page shows the card itself.
fn on_screen(w: Waiting<'_>, page: PageKind, talks: &BTreeSet<String>) -> bool {
    page == PageKind::Inbox || matches!(w.at(), Where::Proposal(c, _) if talks.contains(c.as_str()))
}

fn asking(w: Waiting<'_>) -> Thing {
    Thing {
        kind: Kind::Asks,
        key: w.key().to_owned(),
        words: w.asked(),
        about: None,
        typed: Vec::new(),
        ways: vec![
            Way::Open {
                href: Place::Inbox(w.key()).href(),
            },
            Way::Later {
                card: w.key().to_owned(),
            },
        ],
    }
}

fn answering(id: &str) -> Thing {
    Thing {
        kind: Kind::Answering,
        key: format!("answer/{id}"),
        words: "The secretary is writing an answer.".to_owned(),
        about: Some("The secretary's answer".to_owned()),
        typed: Vec::new(),
        ways: vec![Way::Open {
            href: Place::conversation(id).href(),
        }],
    }
}

impl Model {
    /// The conversations on the screen, as the page or beside it.
    fn talks(&self) -> BTreeSet<String> {
        let beside = self.facts.iter().flat_map(|f| &f.talks);
        self.route
            .conversation
            .iter()
            .cloned()
            .chain(
                beside.map(|about| talked_in(about.as_ref().and_then(|r| r.parse().ok()).as_ref())),
            )
            .collect()
    }

    /// The cards that began to wait after the first whole reading and that no page shows. A reading
    /// that is not whole names no card as new and none as answered.
    fn wait(&mut self) {
        let all = self.waiting.all();
        let talks = self.talks();
        let shown: BTreeSet<&str> = open(&all)
            .filter(|w| on_screen(*w, self.route.page, &talks))
            .map(Waiting::key)
            .collect();
        self.asks.retain(|k| !shown.contains(k.as_str()));
        if !self.waiting.whole() {
            return;
        }
        let waits: BTreeSet<&str> = open(&all).map(Waiting::key).collect();
        self.asks.retain(|k| waits.contains(k.as_str()));
        let first = self.waited.is_none();
        let waited = self.waited.get_or_insert_default();
        for key in waits {
            if waited.insert(key.to_owned()) && !first && !shown.contains(key) {
                self.asks.insert(key.to_owned());
            }
        }
    }

    fn read(&self, facts: &Facts) -> Elsewhere {
        let all = self.waiting.all();
        let here = self.talks();
        facts
            .things()
            .chain(
                open(&all)
                    .filter(|w| self.asks.contains(w.key()))
                    .map(asking),
            )
            .chain(
                self.answering
                    .iter()
                    .flatten()
                    .filter(|id| !here.contains(id.as_str()))
                    .map(|id| answering(id)),
            )
            .collect()
    }

    /// Reads elsewhere again, and says to a screen reader what the middle now says otherwise.
    /// Nothing is met before the device's facts and its register are both here: a failure said
    /// before the page was loaded again would be forgotten, and then said a second time.
    fn settle(&mut self) -> Vec<Effect> {
        let (Some(facts), Some(heard)) = (&self.facts, &self.heard) else {
            return Vec::new();
        };
        let now = self.read(facts);
        let met = match &self.panel {
            Panel::Shut | Panel::Beside => heard.meet(&now),
            Panel::Open { .. } => heard.meet(&now).opened(),
        };
        let mut effects = Vec::new();
        if met != *heard {
            effects.push(keep(&met));
        }
        effects.extend(announced(&self.elsewhere, &now, &met));
        if let Panel::Open { rows, .. } = &mut self.panel {
            *rows = joined(rows, &now);
        }
        self.elsewhere = now;
        self.heard = Some(met);
        effects
    }

    fn facts(&mut self, facts: Facts) -> Vec<Effect> {
        if self.facts.as_ref().is_none_or(|f| f.place != facts.place) {
            self.panel = Panel::Shut;
        }
        if matches!(self.panel, Panel::Beside) && facts.beside.is_empty() {
            self.panel = Panel::Shut;
        }
        if !facts.talks.is_empty() {
            self.answering.get_or_insert_default();
        }
        self.facts = Some(facts);
        self.wait();
        self.settle()
    }

    fn flip(&mut self) -> Vec<Effect> {
        match self.panel {
            Panel::Open { .. } => {
                self.panel = Panel::Shut;
                Vec::new()
            }
            Panel::Shut | Panel::Beside => {
                self.panel = Panel::Open {
                    rows: joined(&[], &self.elsewhere),
                    asked: None,
                };
                self.settle()
            }
        }
    }

    fn flip_beside(&mut self) {
        self.panel = match self.panel {
            Panel::Beside => Panel::Shut,
            Panel::Shut | Panel::Open { .. } => Panel::Beside,
        };
    }

    fn pressed(&mut self, way: Way) -> Vec<Effect> {
        match way {
            // The control is a link, and the shell moves.
            Way::Open { .. } => Vec::new(),
            Way::Later { card } => {
                self.asks.remove(&card);
                self.settle()
            }
            Way::Reset { copy, .. } => {
                if let Panel::Open { asked, .. } = &mut self.panel {
                    *asked = Some(copy);
                }
                Vec::new()
            }
            Way::LetGo { .. } | Way::LetGoWith { .. } | Way::Reload | Way::Dismiss => outright(way),
        }
    }

    fn unasked(&mut self) {
        if let Panel::Open { asked, .. } = &mut self.panel {
            *asked = None;
        }
    }
}

fn keep(heard: &Heard) -> Effect {
    Effect::Other(AppEffect::SetRegister {
        register: Register::Kept {
            key: HEARD.to_owned(),
        },
        value: serde_json::to_value(heard).unwrap_or(serde_json::Value::Null),
    })
}

/// A way the shell takes at once. A link moves by itself, and a card put off or a reset asked once
/// more is the reader's own.
pub(crate) fn outright<A>(way: Way) -> Vec<runtime::Effect<A>> {
    match way {
        Way::Open { .. } | Way::Later { .. } | Way::Reset { .. } => Vec::new(),
        Way::LetGo { held } => press(Press::LetGo { held }),
        Way::LetGoWith { copy, .. } => press(Press::LetGoWith { copy }),
        Way::Reload => press(Press::Reload),
        Way::Dismiss => press(Press::Dismiss),
    }
}

pub(crate) fn press<A>(press: Press) -> Vec<runtime::Effect<A>> {
    vec![runtime::Effect::Other(AppEffect::Strip { press })]
}

/// The sentence of a failure is a status of its own, so its words are not said twice.
fn announced(was: &Elsewhere, now: &Elsewhere, heard: &Heard) -> Option<Effect> {
    let asks: Vec<&str> = now
        .rows()
        .filter(|t| t.kind == Kind::Asks && !was.rows().any(|old| old.key == t.key))
        .map(|t| t.words.as_str())
        .collect();
    if !asks.is_empty() {
        return Some(runtime::alert(asks.join(" ")));
    }
    let sentence = now.sentence(heard).map(|t| &t.key);
    if sentence.is_some_and(|key| !was.rows().any(|t| t.key == *key)) || was.words() == now.words()
    {
        return None;
    }
    Some(Effect::Announce {
        words: now
            .words()
            .map_or_else(|| QUIET.to_owned(), |words| words.longest),
        politeness: prosopon::Politeness::Polite,
    })
}

fn thing<M: Clone + 'static>(t: &Thing, pressed: impl Fn(Way) -> M) -> Node<M> {
    let class = if t.kind.failed() {
        "elsewhere failed"
    } else {
        "elsewhere"
    };
    view! { Div {Class => class} [
        view! { Div "elsewherewords" [t.words.clone()] },
        view! { Div "elsewheretyped" => t.typed.iter().enumerate().map(|(n, line)| {
            (n.to_string(), view! { Div "elsewhereline" [line.clone()] })
        }) },
        row(t.ways.iter().map(|way| {
            let go = match way {
                Way::Open { href } => Go::Link(href.clone()),
                Way::Later { .. }
                | Way::LetGo { .. }
                | Way::LetGoWith { .. }
                | Way::Reset { .. }
                | Way::Reload
                | Way::Dismiss => Go::Act(pressed(way.clone())),
            };
            (way.label(), button(way.label(), go))
        })),
    ] }
}

/// A reset loses what the box has not, so it is asked once more in the row's own place.
fn question<M: Clone + 'static>(drops: Option<usize>, reset: M, keep: M) -> Node<M> {
    let lost = match drops {
        None => "Every change not yet at the box will be lost.".to_owned(),
        Some(0) => "No change will be lost.".to_owned(),
        Some(1) => "1 change not yet at the box will be lost.".to_owned(),
        Some(n) => format!("{n} changes not yet at the box will be lost."),
    };
    view! { Div "elsewhere" [
        view! { Div "elsewherewords" [format!("Reset this copy from the box? {lost}")] },
        row([
            ("reset", button("Reset this copy", Go::Act(reset))),
            ("keep", button("Keep this copy", Go::Act(keep))),
        ]),
    ] }
}

/// The question a thing's row shows in its place, where its reset was pressed.
fn asked_of(t: &Thing, asked: Option<&str>) -> Option<(String, Option<usize>)> {
    t.ways.iter().find_map(|way| match way {
        Way::Reset { copy, drops } if Some(copy.as_str()) == asked => Some((copy.clone(), *drops)),
        Way::Reset { .. }
        | Way::Open { .. }
        | Way::Later { .. }
        | Way::LetGo { .. }
        | Way::LetGoWith { .. }
        | Way::Reload
        | Way::Dismiss => None,
    })
}

/// A thing that stands with its ways out, or the question its reset asks. The panel and Settings
/// draw it alike.
pub(crate) fn standing<M: Clone + 'static>(
    t: &Thing,
    asked: Option<&str>,
    pressed: impl Fn(Way) -> M,
    reset: impl FnOnce(String) -> M,
    keep: M,
) -> Node<M> {
    match asked_of(t, asked) {
        Some((copy, drops)) => question(drops, reset(copy), keep),
        None => thing(t, pressed),
    }
}

/// A link to the page on the screen moves nothing, so its row has none.
fn drawn(row: &Row, asked: Option<&str>, here: Option<&str>) -> Node<Msg> {
    match row {
        Row::Settled(t) => view! { Div "elsewhere settled" [
            view! { Div "elsewherewords" [t.about.as_ref().unwrap_or(&t.words).clone()] },
            view! { Div "elsewhereend" [t.kind.ended()] },
        ] },
        Row::Stands(t) => {
            let mut t = t.clone();
            t.ways
                .retain(|way| !matches!(way, Way::Open { href } if Some(href.as_str()) == here));
            standing(&t, asked, Msg::Pressed, Msg::Reset, Msg::Keep)
        }
    }
}

fn panel(m: &Model) -> Node<Msg> {
    let Panel::Open { rows, asked } = &m.panel else {
        return view! { Div "elsewheres" [] };
    };
    if rows.is_empty() {
        return view! { Div "elsewheres" [
            view! { Div "elsewhere" [NOTHING] },
        ] };
    }
    let here = m.facts.as_ref().map(|f| f.place.as_str());
    view! { Div "elsewheres" => rows.iter().map(|r| {
        (r.thing().key.clone(), drawn(r, asked.as_deref(), here))
    }) }
}

fn bar(facts: Option<&Facts>) -> Bar<Msg> {
    match facts.map(|f| &f.secretary) {
        Some(Secretary::Offered) => {
            Back::Nowhere.beside("Secretary", Go::Link(crate::route::Route::Aside.href()))
        }
        Some(Secretary::Here) | None => Back::Nowhere.into(),
    }
}

/// The bar's tabs, which the shell puts in the slot, and what fits beside the page. Where nothing fits there is
/// no button.
fn tabs(beside: &[Beside], panel: &Panel) -> Node<Msg> {
    let fold = match panel {
        Panel::Beside => Fold::Open,
        Panel::Shut | Panel::Open { .. } => Fold::Shut,
    };
    let sheet = || {
        Sheet::new(
            Sheeted::Beside.id(),
            BESIDE,
            fold,
            "beside-body",
            Edge::Foot(Inset::NONE),
            Opener::Page,
        )
        .drawn(Msg::Beside, || {
            row(beside.iter().map(|b| {
                (
                    b.label.as_str(),
                    button(b.label.as_str(), Go::Link(b.to.clone())),
                )
            }))
        })
    };
    let offered = (!beside.is_empty()).then(|| {
        view! { Div "besides" [
            button(BESIDE, Go::Act(Msg::Beside)),
            sheet(),
        ] }
    });
    view! { Div "tabsbeside" [view! { Div "tabslot" [] }, offered] }
}

#[derive(Debug)]
pub enum Strip {}

impl Program for Strip {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = Flags;
    type Slot = Slot<Hold, Never>;
    type Sub = runtime::Sub;

    fn init(_: Flags) -> (Model, Vec<Effect>) {
        let m = Model {
            waiting: Readings::of(&CHAINS),
            route: Route::default(),
            waited: None,
            asks: BTreeSet::new(),
            answering: None,
            facts: None,
            heard: None,
            elsewhere: Elsewhere::default(),
            panel: Panel::Shut,
        };
        (m, Vec::new())
    }

    crate::runtime::holds_input!();

    fn subscriptions(m: &Model) -> Listening<Hold, Never> {
        m.waiting
            .listening(Hold::Rows)
            .chain([
                watch(Hold::Route, Local::Route),
                watch(
                    Hold::Heard,
                    Local::Kept {
                        key: HEARD.to_owned(),
                    },
                ),
                watch(Hold::Shell, Local::Shell),
            ])
            .chain(
                // To ask it is to load the lines, which no other page needs.
                m.answering
                    .is_some()
                    .then(|| watch(Hold::Answering, Local::Answering)),
            )
            .collect()
    }

    fn update(m: &mut Model, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Host(input) => match *input {
                Input::Context(_) | Input::Moved { .. } => Vec::new(),
                Input::Held { ask, reading, .. } => match ask {
                    Hold::Rows(w) => {
                        m.waiting.held(w, reading);
                        m.wait();
                        m.settle()
                    }
                    Hold::Route => {
                        if let Reading::Val { v } = read::<Route>(reading) {
                            if v.talks() {
                                m.answering.get_or_insert_default();
                            }
                            m.route = v;
                            m.wait();
                        }
                        m.settle()
                    }
                    Hold::Answering => {
                        if let Reading::Val { v } = read::<Vec<String>>(reading) {
                            m.answering = Some(v);
                        }
                        m.settle()
                    }
                    // This program alone writes it, so what it holds is newer than any later reading.
                    Hold::Heard => {
                        let kept = match read::<Option<Heard>>(reading) {
                            Reading::Loading => None,
                            Reading::Val { v } => Some(v.unwrap_or_default()),
                            // What an older build kept, which this one does not read.
                            Reading::Error { .. } => Some(Heard::default()),
                        };
                        m.heard = m.heard.take().or(kept);
                        m.settle()
                    }
                    Hold::Shell => match read::<Option<Facts>>(reading) {
                        Reading::Val { v: Some(facts) } => m.facts(facts),
                        Reading::Val { v: None } | Reading::Loading | Reading::Error { .. } => {
                            Vec::new()
                        }
                    },
                },
                Input::Answered { ask, .. }
                | Input::Kept { ask, .. }
                | Input::Changed { ask, .. }
                | Input::Heard { ask, .. }
                | Input::Opened { ask }
                | Input::Lost { ask } => match ask {},
            },
            Msg::Flip => m.flip(),
            Msg::Pressed(way) => m.pressed(way),
            Msg::Reset(copy) => {
                m.unasked();
                press(Press::Reset { copy })
            }
            Msg::Keep => {
                m.unasked();
                Vec::new()
            }
            Msg::Beside => {
                m.flip_beside();
                Vec::new()
            }
        }
    }

    fn view(m: &Model) -> Node<Msg> {
        let (matter, network) = m.elsewhere.mark();
        let news = match m.elsewhere.words() {
            None => News::Quiet(
                if m.facts.is_some() && m.heard.is_some() {
                    QUIET
                } else {
                    "Reading…"
                }
                .to_owned(),
            ),
            Some(words) => News::Said {
                matter,
                network,
                longest: words.longest,
                shorter: words.shorter,
                aside: m
                    .heard
                    .as_ref()
                    .and_then(|heard| m.elsewhere.sentence(heard))
                    .map(|t| t.words.clone()),
            },
        };
        let fold = match m.panel {
            Panel::Shut | Panel::Beside => Fold::Shut,
            Panel::Open { .. } => Fold::Open,
        };
        Topline::new(Sheeted::Strip.id(), news, fold, Msg::Flip)
            .with_tabs(tabs(m.facts.as_ref().map_or(&[], |f| &f.beside), &m.panel))
            .alone(bar(m.facts.as_ref()), || panel(m))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elsewhere::laws::elsewhere;
    use crate::facts::Build;
    use crate::link::Link;
    use crate::runtime::Keys;
    use proptest::prelude::*;
    use serde_json::json;

    #[derive(Debug, Clone)]
    enum Moment {
        /// What the device holds changed, on this page.
        Told(Elsewhere),
        Moved,
        Flip,
    }

    fn moments() -> impl Strategy<Value = Vec<Moment>> {
        proptest::collection::vec(
            prop_oneof![
                3 => elsewhere().prop_map(Moment::Told),
                1 => Just(Moment::Moved),
                2 => Just(Moment::Flip),
            ],
            0..10,
        )
    }

    fn told(place: &str, e: &Elsewhere) -> Facts {
        Facts {
            place: place.to_owned(),
            secretary: Secretary::Here,
            beside: Vec::new(),
            talks: Vec::new(),
            link: Link::Connected,
            held: e.rows().cloned().collect(),
            syncing: Vec::new(),
            left: Vec::new(),
            unsigning: None,
            build: Build::None,
        }
    }

    /// How one source of what waits answered: the proposals with these cards, a chain with none.
    #[derive(Debug, Clone)]
    enum Came {
        Out,
        Failed,
        Whole(BTreeSet<String>),
    }

    fn came() -> impl Strategy<Value = Came> {
        prop_oneof![
            1 => Just(Came::Out),
            1 => Just(Came::Failed),
            4 => proptest::collection::btree_set("[a-f]", 0..6).prop_map(Came::Whole),
        ]
    }

    fn reading(source: usize, came: &Came) -> Reading<viewtree::Answer> {
        let body = match came {
            Came::Out => return Reading::Loading,
            Came::Failed => return Reading::Error { e: String::new() },
            Came::Whole(_) if source < CHAINS.len() => {
                json!({"at": "2026-10-05T04:00:00", "read": {}, "entries": [], "failed": [], "next": null})
            }
            Came::Whole(cards) => json!({"at": "", "proposals": cards.iter().map(|id| json!({
                "id": id, "asked": format!("proposal:{id}/0"), "serves": null, "headline": "",
                "by": {"kind": "secretary"}, "why": "", "state": {"kind": "open"},
                "at": "2026-09-01T00:00:00Z",
            })).collect::<Vec<_>>()}),
        };
        Reading::Val {
            v: viewtree::Answer::Done {
                body: viewtree::Text::printed(&body),
            },
        }
    }

    fn opened(heard: Heard) -> Model {
        let (mut m, _) = Strip::init(Flags {
            context: Context::writer(Keys::Touch),
        });
        m.heard = Some(heard);
        m
    }

    fn live(m: &mut Model, moment: &Moment) -> Vec<Effect> {
        match moment {
            Moment::Told(e) => {
                let place = m.facts.as_ref().map_or("#life", |f| &f.place).to_owned();
                m.facts(told(&place, e))
            }
            Moment::Moved => {
                let place = m.facts.as_ref().map_or("#life", |f| &f.place).to_owned() + "/x";
                let e = m.elsewhere.clone();
                m.facts(told(&place, &e))
            }
            Moment::Flip => m.flip(),
        }
    }

    fn keys(m: &Model) -> Vec<String> {
        match &m.panel {
            Panel::Shut | Panel::Beside => Vec::new(),
            Panel::Open { rows, .. } => rows.iter().map(|r| r.thing().key.clone()).collect(),
        }
    }

    proptest! {
        /// No row moves under a finger, and none is missing: while the panel is open its rows only
        /// grow at the end, and those that stand are what is so elsewhere.
        #[test]
        fn an_open_panel_only_grows_at_its_end(before in moments(), e in elsewhere()) {
            let mut m = opened(Heard::default());
            for moment in &before {
                live(&mut m, moment);
            }
            let was = keys(&m);
            live(&mut m, &Moment::Told(e.clone()));
            let now = keys(&m);
            prop_assert_eq!(&now[..was.len()], &was[..]);
            if let Panel::Open { rows, .. } = &m.panel {
                let stand: Elsewhere = rows
                    .iter()
                    .filter_map(|r| match r {
                        Row::Stands(t) => Some(t.clone()),
                        Row::Settled(_) => None,
                    })
                    .collect();
                prop_assert_eq!(stand, e);
            }
        }

        #[test]
        fn a_move_shuts_the_panel(before in moments()) {
            let mut m = opened(Heard::default());
            for moment in before.iter().chain([&Moment::Moved]) {
                live(&mut m, moment);
            }
            prop_assert!(matches!(m.panel, Panel::Shut));
        }

        /// A page loaded again says the sentence it said before, and no other.
        #[test]
        fn what_was_said_outlives_the_page(before in moments(), e in elsewhere()) {
            let mut m = opened(Heard::default());
            for moment in before.iter().chain([&Moment::Told(e.clone())]) {
                live(&mut m, moment);
            }
            let kept = serde_json::to_string(&m.heard).unwrap_or_default();
            let read: Option<Heard> = prodrome_json::from_str(&kept).unwrap_or_default();
            let mut again = opened(read.unwrap_or_default());
            let written = live(&mut again, &Moment::Told(e));
            prop_assert_eq!(&again.heard, &m.heard);
            let wrote = written.iter().any(|w| matches!(w, Effect::Other(AppEffect::SetRegister { .. })));
            prop_assert!(!wrote);
        }

        /// What asks is spoken in its own words, whatever else came with it.
        #[test]
        fn a_new_ask_is_an_alert(before in elsewhere(), e in elsewhere()) {
            let mut m = opened(Heard::default());
            live(&mut m, &Moment::Told(before.clone()));
            let new = |t: &&Thing| {
                t.kind == Kind::Asks && before.rows().all(|old| old.key != t.key)
            };
            let asks: Vec<&str> = e.rows().filter(new).map(|t| t.words.as_str()).collect();
            let said = live(&mut m, &Moment::Told(e.clone()));
            let alert = (!asks.is_empty()).then(|| runtime::alert(asks.join(" ")));
            prop_assert_eq!(
                said.iter().filter(|w| matches!(w, Effect::Announce { politeness: prosopon::Politeness::Assertive, .. })).collect::<Vec<_>>(),
                alert.iter().collect::<Vec<_>>()
            );
        }

        /// Until both are read, a failure said before is not taken for a new one.
        #[test]
        fn nothing_is_said_before_the_register_is_read(e in elsewhere()) {
            let mut m = opened(Heard::default());
            m.heard = None;
            prop_assert!(live(&mut m, &Moment::Told(e)).is_empty());
            prop_assert!(m.elsewhere.words().is_none());
        }

        /// A card is new only against a whole reading: none of the first is ever among the asks, and
        /// one that joins a later one is.
        #[test]
        fn a_card_asks_only_where_it_joins_a_later_whole_reading(
            readings in proptest::collection::vec((0..=CHAINS.len(), came()), 0..24),
        ) {
            let mut m = opened(Heard::default());
            let mut sources = vec![Came::Out; CHAINS.len() + 1];
            let mut first: Option<BTreeSet<String>> = None;
            let mut named = BTreeSet::new();
            for (source, came) in readings {
                m.waiting.held(
                    CHAINS.get(source).map_or(Watched::Proposals, |c| Watched::Decisions((*c).to_owned())),
                    reading(source, &came),
                );
                m.wait();
                sources[source] = came;
                let whole: Option<Vec<&BTreeSet<String>>> = sources
                    .iter()
                    .map(|s| match s {
                        Came::Whole(cards) => Some(cards),
                        Came::Out | Came::Failed => None,
                    })
                    .collect();
                if whole.is_some()
                    && let Came::Whole(cards) = &sources[CHAINS.len()]
                {
                    if first.is_some() {
                        prop_assert!(cards.difference(&named).all(|k| m.asks.contains(k)));
                    }
                    first.get_or_insert_with(|| cards.clone());
                    named.extend(cards.iter().cloned());
                }
                prop_assert!(first.iter().flatten().all(|k| !m.asks.contains(k)));
                prop_assert!(m.asks.is_subset(&named));
            }
        }
    }
}
