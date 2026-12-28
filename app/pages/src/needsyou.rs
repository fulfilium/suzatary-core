//! The popup of what newly waits: anything that starts waiting after the app opened pops up
//! until it stops waiting, its page is on screen, or the owner closes it.

use prodrome_json::FromJson;
use std::collections::BTreeSet;

use ts_rs::TS;
use viewtree::Attr::{Href, Role, Title, Type};
use viewtree::{Node, Program, view};

use crate::places::Place;
use crate::runtime::{self, Context, Listening, Local};
use crate::waiting::{CHAINS, Readings, Waiting, Watched, Where, open};
use prosopon::{Never, Slot, read, watch};

#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "NeedsYouFlags")]
pub struct Flags {
    pub context: Context,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, FromJson, TS)]
#[ts(rename = "Where")]
pub struct Route {
    pub(crate) page: PageKind,
    /// The conversation the address names, if it names one.
    pub(crate) conversation: Option<String>,
    /// The todo open beside the list, or in the Typst list, `""` for none.
    pub(crate) selected: String,
    /// What the list puts in its add sheet, shared from another app, `""` for nothing.
    pub(crate) shared: String,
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
}

viewtree::kinded!(Hold: Rows, Route);

pub(crate) type Effect = runtime::Effect<Never>;
pub type Input = runtime::Input<Hold, Never>;

#[derive(Debug, Clone)]
pub struct Model {
    readings: Readings,
    route: Route,
    baseline: Option<BTreeSet<String>>,
    shown: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Host(Box<Input>),
    Close(String),
}

#[derive(Debug)]
pub enum NeedsYou {}

/// A popup over its page would cover the button it is about.
fn on_screen(w: Waiting<'_>, route: &Route) -> bool {
    route.page == PageKind::Inbox
        || (route.page == PageKind::Conversation
            && matches!(w.at(), Where::Proposal(c, _) if Some(c.as_str()) == route.conversation.as_deref()))
}

impl NeedsYou {
    fn draw(m: &mut Model) {
        if !m.readings.read() {
            m.baseline = None;
            return;
        }
        let all = m.readings.all();
        let waiting: Vec<Waiting<'_>> = open(&all).collect();
        let keys: BTreeSet<String> = waiting.iter().map(|w| w.key().to_owned()).collect();
        let route = &m.route;
        m.shown.retain(|k| {
            waiting
                .iter()
                .any(|w| w.key() == k && !on_screen(*w, route))
        });
        if let Some(base) = &m.baseline {
            for w in &waiting {
                let k = w.key().to_owned();
                if !base.contains(&k) && !m.shown.contains(&k) && !on_screen(*w, route) {
                    m.shown.push(k);
                }
            }
        }
        m.baseline = Some(keys);
    }
}

impl Program for NeedsYou {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = Flags;
    type Slot = Slot<Hold, Never>;
    type Sub = runtime::Sub;

    fn init(_: Flags) -> (Model, Vec<Effect>) {
        let m = Model {
            readings: Readings::of(&CHAINS),
            route: Route::default(),
            baseline: None,
            shown: Vec::new(),
        };
        (m, Vec::new())
    }

    crate::runtime::holds_input!();

    fn subscriptions(m: &Model) -> Listening<Hold, Never> {
        m.readings
            .listening(Hold::Rows)
            .chain([watch(Hold::Route, Local::Route)])
            .collect()
    }

    fn update(m: &mut Model, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Host(input) => match *input {
                Input::Context(_) | Input::Moved { .. } => {}
                Input::Held {
                    ask: Hold::Rows(w),
                    reading,
                    ..
                } => {
                    m.readings.held(w, reading);
                    NeedsYou::draw(m);
                }
                Input::Held {
                    ask: Hold::Route,
                    reading,
                    ..
                } => {
                    if let viewtree::kit::Reading::Val { v } = read::<Route>(reading) {
                        m.route = v;
                        NeedsYou::draw(m);
                    }
                }
                Input::Answered { ask, .. }
                | Input::Kept { ask, .. }
                | Input::Changed { ask, .. }
                | Input::Heard { ask, .. }
                | Input::Opened { ask }
                | Input::Lost { ask } => match ask {},
            },
            Msg::Close(k) => m.shown.retain(|s| *s != k),
        }
        Vec::new()
    }

    fn view(m: &Model) -> Node<Msg> {
        let all = m.readings.all();
        view! { Div "needsyous" => m.shown.iter().filter_map(|k| all.iter().find(|w| w.key() == k)).map(|w| {
            let k = w.key().to_owned();
            (k.clone(), view! { Div "needsyou" {Role => "alert"} [
                view! { Div "needsyouhead" ["Needs you"] },
                view! { Div "needsyoutext" [w.asked()] },
                view! { Div "needsyourow" [
                    view! { A "needsyouopen" {Href => Place::Inbox(&k).href()} @click(Msg::Close(k.clone())) ["Open"] },
                    view! { Button "needsyouclose" {Type => "button", Title => "Later"} @click(Msg::Close(k.clone())) ["×"] },
                ] },
            ] })
        }) }
    }
}
