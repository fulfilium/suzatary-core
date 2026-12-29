//! The strip over every page: the way back, what is so elsewhere, and the way to the secretary.
//! It reads the place and the readings the app holds, and no page tells it anything.

use prodrome_json::FromJson;
use serde::Serialize;
use std::collections::BTreeSet;
use suzatary_conversations::secretary::store::AnswerState;
use suzatary_topics::wire::topics::{ConversationRow, ConversationsPayload, RowWords};
use ts_rs::TS;
use viewtree::Attr::Class;
use viewtree::kit::Reading;
use viewtree::{Node, Program, view};

use crate::conversation::talked_in;
use crate::desk::By;
use crate::elsewhere::{Elsewhere, Heard, Kind, Thing, Way};
use crate::facts::{Door, Facts};
use crate::layers::Sheeted;
use crate::places::Place;
use crate::runtime::{self, AppEffect, Context, Listening, Local, Register};
use crate::waiting::{CHAINS, Readings, Waiting, Watched, Where, open};
use components::stack::Named;
use components::topline::{News, Topline};
use components::{Back, Bar, Fold, Go, button, row};
use prosopon::{Never, Slot, read, watch};

const QUIET: &str = "Up to date";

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
    Unknown,
}

#[derive(Debug, Clone, PartialEq, PartialOrd, Ord, Eq)]
pub enum Hold {
    Rows(Watched),
    Route,
    Conversations,
    Heard,
    Shell,
}
viewtree::kinded!(Hold: Rows, Route, Conversations, Heard, Shell);

/// What the shell does for the strip. Each is an act the app has outside the strip too.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "StripPress")]
pub(crate) enum Press {
    /// The page the history has behind, and `to` where it has none.
    Back {
        to: String,
    },
    Secretary,
    LetGo {
        held: String,
    },
    LetGoWith {
        copy: String,
    },
    Reset {
        copy: String,
    },
    Reload,
    Dismiss,
}

pub(crate) type Effect = runtime::Effect<Never>;
pub type Input = runtime::Input<Hold, Never>;

#[derive(Clone)]
pub struct Model {
    waiting: Readings,
    route: Route,
    /// The cards that waited already when the app opened: `None` until they are read.
    waited: Option<BTreeSet<String>>,
    /// The cards that began to wait since, less those the person put off.
    asks: BTreeSet<String>,
    /// `None` until this tab has shown a talk.
    conversations: Option<Vec<ConversationRow>>,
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
    Back(String),
    Secretary,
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
fn on_screen(w: Waiting<'_>, page: PageKind, talk: Option<&str>) -> bool {
    page == PageKind::Inbox || matches!(w.at(), Where::Proposal(c, _) if Some(c.as_str()) == talk)
}

fn asking(w: Waiting<'_>) -> Thing {
    Thing {
        kind: Kind::Asks,
        key: w.key().to_owned(),
        words: w.asked(),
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

fn answering(row: &ConversationRow) -> Thing {
    let title = match &row.words {
        RowWords::Read { title, .. } => title.as_str(),
        RowWords::NotHere { .. } | RowWords::Unread {} => "",
    };
    Thing {
        kind: Kind::Answering,
        key: format!("answer/{}", row.id),
        words: if title.is_empty() {
            "The secretary is writing an answer.".to_owned()
        } else {
            format!("The secretary is writing an answer in “{title}”.")
        },
        typed: Vec::new(),
        ways: vec![Way::Open {
            href: Place::conversation(&row.id).href(),
        }],
    }
}

impl Model {
    /// The conversation on the screen, as the page or beside it.
    fn talk(&self) -> Option<String> {
        self.route.conversation.clone().or_else(|| {
            self.facts.as_ref().and_then(|f| match &f.door {
                Door::Talk { about } => Some(talked_in(about.parse().ok().as_ref())),
                Door::Secretary | Door::Empty => None,
            })
        })
    }

    /// The cards that began to wait after the first reading and that no page shows.
    fn wait(&mut self) {
        if !self.waiting.read() {
            self.waited = None;
            return;
        }
        let all = self.waiting.all();
        let talk = self.talk();
        let hidden: Vec<Waiting<'_>> = open(&all)
            .filter(|w| !on_screen(*w, self.route.page, talk.as_deref()))
            .collect();
        self.asks.retain(|k| hidden.iter().any(|w| w.key() == k));
        if let Some(waited) = &self.waited {
            self.asks.extend(
                hidden
                    .iter()
                    .map(|w| w.key())
                    .filter(|k| !waited.contains(*k))
                    .map(str::to_owned),
            );
        }
        self.waited = Some(open(&all).map(|w| w.key().to_owned()).collect());
    }

    fn read(&self, facts: &Facts) -> Elsewhere {
        let all = self.waiting.all();
        let here = self.talk();
        facts
            .things()
            .chain(
                open(&all)
                    .filter(|w| self.asks.contains(w.key()))
                    .map(asking),
            )
            .chain(
                self.conversations
                    .iter()
                    .flatten()
                    .filter(|row| matches!(row.answer, AnswerState::Writing))
                    .filter(|row| Some(row.id.as_str()) != here.as_deref())
                    .map(answering),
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
            Panel::Shut => heard.meet(&now),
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
        if matches!(facts.door, Door::Talk { .. }) {
            self.conversations.get_or_insert_default();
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
            Panel::Shut => {
                self.panel = Panel::Open {
                    rows: joined(&[], &self.elsewhere),
                    asked: None,
                };
                self.settle()
            }
        }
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
            view! { Div "elsewherewords" [t.words.clone()] },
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
    let back = match facts.and_then(|f| f.back.as_ref()) {
        None => Back::Nowhere,
        Some(back) => Back::To(
            back.label.as_str().into(),
            match back.by {
                By::Behind => Go::Act(Msg::Back(back.to.clone())),
                By::Link => Go::Link(back.to.clone()),
            },
        ),
    };
    match facts.map(|f| &f.door) {
        Some(Door::Secretary) => back.beside("Secretary", Go::Act(Msg::Secretary)),
        Some(Door::Talk { .. } | Door::Empty) | None => Bar::from(back),
    }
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
            conversations: None,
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
                // To read the talks is to pull the lines, which no other page needs.
                m.conversations
                    .is_some()
                    .then(|| watch(Hold::Conversations, Local::Conversations)),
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
                                m.conversations.get_or_insert_default();
                            }
                            m.route = v;
                            m.wait();
                        }
                        m.settle()
                    }
                    Hold::Conversations => {
                        if let Reading::Val { v } = read::<ConversationsPayload>(reading) {
                            m.conversations = Some(v.conversations);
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
            Msg::Back(to) => press(Press::Back { to }),
            Msg::Secretary => press(Press::Secretary),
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
            Panel::Shut => Fold::Shut,
            Panel::Open { .. } => Fold::Open,
        };
        Topline::new(Sheeted::Strip.id(), news, fold, Msg::Flip)
            .with_tabs(view! { Div "tabslot" [] })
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
            back: None,
            door: Door::Secretary,
            link: Link::Connected,
            held: e.rows().cloned().collect(),
            syncing: Vec::new(),
            left: Vec::new(),
            unsigning: None,
            build: Build::None,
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
            Panel::Shut => Vec::new(),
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
    }
}
