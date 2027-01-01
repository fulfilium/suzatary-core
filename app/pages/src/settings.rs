//! Settings: what is connected, by group, and this device.

use components::{Chosen, Go, choice};
use prodrome_json::FromJson;
use prosopon::ToastKind;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use suzatary_topics::wire::topics::ProposalRow;

use suzatary_api::wire;
use suzatary_cards::wire::cards::{Offer, Overview, OverviewGroup, OverviewLine, PhoneApp};
use suzatary_connect::connect::{Group, Standing};
use suzatary_health::health::Failure;
use ts_rs::TS;
use viewtree::Attr::{Class, Data, Disabled, Href, Type};
use viewtree::kit::{Reading, button, disclosure};
use viewtree::node::slot;
use viewtree::state::ObjectKey;
use viewtree::{Node, Program, Sealed, view};

use crate::card::{self, Cards, Drawn, Placed};
use crate::chrome::{self, Chrome, Masthead, Pressing, Shape, inline_wait, para};
use crate::elsewhere::{Elsewhere, Way};
use crate::facts::Facts;
use crate::form::{self, Refusal};
use crate::link::Live;
use crate::pairlink::PairLink;
use crate::part::part;
use crate::pending::{Asks, Heard, Pending};
use crate::phone_push::Notice;
use crate::places::{Place, Question};
use crate::runtime::{self, AppEffect, Body, Context, Gate, Listening, Local};
use crate::strip::{self, Press};
use crate::waiting::{Readings, Row, Watched};
use crate::zone::when;
use prosopon::{Held, Slot, hold, read, stream, watch};
use viewtree::Answer;
use viewtree::answer::NO_ANSWER;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, FromJson, TS)]
#[serde(tag = "type")]
#[ts(rename = "SettingsSection")]
pub enum Section {
    Top,
    Device,
}

impl Section {
    /// The address's `at` word, empty for the top.
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Section::Top => "",
            Section::Device => "device",
        }
    }
}

const FIRST_CONTROL: &str = "device";

#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "SettingsFlags")]
pub struct Flags {
    pub context: Context,
    pub at: Section,
}

#[derive(Debug, Clone, PartialEq, PartialOrd, Ord, Eq)]
pub enum Hold {
    Overview,
    Device,
    Asks,
    Rows(Watched),
    Card(card::Held),
    Shell,
}

viewtree::kinded!(Hold: Overview, Device, Asks, Rows, Card, Shell);

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Ord, Eq)]
pub enum Stream {
    Overview,
}

viewtree::kinded!(Stream: Overview);

#[derive(Debug, Clone, FromJson, TS)]
pub(crate) struct ThisDevice {
    pub(crate) persist: Persist,
    pub(crate) usage: Usage,
    pub(crate) budget: f64,
    pub(crate) host: String,
    pub(crate) signing: Signing,
    pub(crate) left_out: Vec<LeftOut>,
    pub(crate) app: PhoneApp,
}

/// What a reading of this device left out, or a word on a copy it keeps, by its own name.
#[derive(Debug, Clone, FromJson, TS)]
pub(crate) struct LeftOut {
    pub(crate) name: String,
    pub(crate) why: String,
    pub(crate) resting: Vec<String>,
}

#[derive(Debug, Clone, Copy, FromJson, TS)]
#[serde(tag = "type")]
pub(crate) enum Persist {
    Unsupported,
    Granted,
    Denied,
}

#[derive(Debug, Clone, Copy, FromJson, TS)]
pub(crate) struct Usage {
    pub(crate) bytes: f64,
    pub(crate) count: u32,
}

#[derive(Debug, Clone, FromJson, TS)]
#[serde(tag = "type")]
pub(crate) enum Signing {
    Unheard,
    Reads,
    Unsupported { e: String },
    Unreadable { e: String },
    Keyed { key: String, standing: KeyStanding },
}

impl Signing {
    /// The public key this device signs with, where it has one.
    pub(crate) fn key(&self) -> Option<&str> {
        match self {
            Self::Keyed { key, .. } => Some(key),
            Self::Unheard | Self::Reads | Self::Unsupported { .. } | Self::Unreadable { .. } => {
                None
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, FromJson, TS)]
#[serde(rename_all = "snake_case")]
pub(crate) enum KeyStanding {
    Trusted,
    Untrusted,
    Revoked,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Act {
    Begin { template: String, title: String },
    AskTrust { key: String },
    Renew,
    Pair { code: String },
    Replace { handle: String },
    Register { digest: String },
}

impl Act {
    fn effect(&self) -> Effect {
        let post = |q: Question, body| Effect::Post {
            ask: Ask::Run(self.clone()),
            path: q.path(),
            body,
        };
        match self {
            Act::Begin { template, title } => Effect::Other(AppEffect::Core {
                ask: Ask::Run(self.clone()),
                question: runtime::Core::Line {
                    line: runtime::Sealing::SetUp {
                        template: template.clone(),
                        title: title.clone(),
                    },
                },
            }),
            Act::AskTrust { key } => post(
                Question::Device,
                Body::Device(wire::DeviceAsked::Key(wire::KeyAsked { key: key.clone() })),
            ),
            Act::Renew => Effect::Other(AppEffect::NewKey {
                ask: Ask::Run(self.clone()),
            }),
            Act::Pair { code } => post(
                Question::Device,
                Body::Device(wire::DeviceAsked::Code(wire::Pairing {
                    code: code.clone(),
                })),
            ),
            Act::Replace { handle } => runtime::act(
                Ask::Run(self.clone()),
                runtime::Act::Replace {
                    handle: handle.clone(),
                },
            ),
            Act::Register { digest } => runtime::act(
                Ask::Run(self.clone()),
                runtime::Act::Register {
                    digest: digest.clone(),
                },
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Run(Act),
    Card(card::Asking),
    Reread,
}

viewtree::kinded!(Ask: Run, Card, Reread);
pub(crate) type Effect = runtime::Effect<Ask>;
pub(crate) type Input = runtime::Input<Hold, Ask, Stream>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pairing {
    Closed,
    Open {
        code: String,
        said: Refusal,
    },
    /// An ask that trusts this device went to the box. It stands until the chain reads this key as
    /// trusted, whatever the box answered.
    Asked {
        trust: Trust,
        reply: Reply,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trust {
    Code(String),
    Key(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    Awaited,
    Lost,
}

impl Trust {
    fn of(act: &Act) -> Option<Trust> {
        match act {
            Act::Pair { code } => Some(Trust::Code(code.clone())),
            Act::AskTrust { key } => Some(Trust::Key(key.clone())),
            Act::Begin { .. } | Act::Renew | Act::Replace { .. } | Act::Register { .. } => None,
        }
    }

    fn act(&self) -> Act {
        match self {
            Trust::Code(code) => Act::Pair { code: code.clone() },
            Trust::Key(key) => Act::AskTrust { key: key.clone() },
        }
    }
}

impl Pairing {
    fn lost(&mut self) {
        if let Pairing::Asked { reply, .. } = self {
            *reply = Reply::Lost;
        }
    }

    /// A wrong code, said under the code's field, which stays open.
    fn refused(&mut self, words: &str) {
        if let Pairing::Asked {
            trust: Trust::Code(code),
            ..
        } = self
        {
            let mut said = Refusal::default();
            said.say(words);
            *self = Pairing::Open {
                code: code.clone(),
                said,
            };
        }
    }

    /// A key's ask the box refused: it has no field to say it under, so the card closes and a toast says it.
    fn dropped(&mut self) {
        if let Pairing::Asked {
            trust: Trust::Key(_),
            ..
        } = self
        {
            *self = Pairing::Closed;
        }
    }
}

#[derive(Debug, Clone)]
pub struct Model {
    context: Context,
    arriving: Section,
    overview: Held<Overview>,
    device: Reading<Option<ThisDevice>>,
    rows: Readings,
    cards: Cards,
    pairing: Pairing,
    renewal: Pressing,
    /// Each open grant's link, as a line drew the two together: kept until the person says yes to
    /// the grant, since the overview the box answers once the grant is performed names it no more.
    beside: BTreeMap<card::Key, card::Key>,
    /// Each grant the person said yes to, with its link: the link is sent again once the rows say
    /// the grant is performed.
    following: BTreeMap<card::Key, card::Key>,
    /// The cards whose typed value the tab keeps, so that the grant a refused link waits for can
    /// send it again: each until its card asks no more.
    kept: BTreeSet<card::Key>,
    registers: Registers,
    asks: Heard,
    shell: Option<Facts>,
    /// The copy whose reset is asked once more.
    resetting: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Registers {
    Unheard,
    Digest(String),
}

#[derive(Debug, Clone)]
pub enum Msg {
    Host(Box<Input>),
    Run(Act),
    Pairing(Pairing),
    Renewal(Pressing),
    Retry,
    PhoneSettings,
    Card(card::Key, card::Ev),
    Pressed(Way),
    Reset(String),
    Keep,
    Chain(String),
    Theme(Theme),
}

/// Light, dark, or the machine's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Theme {
    Auto,
    Light,
    Dark,
}

#[derive(Debug)]
pub enum Settings {}

/// The cards the overview's lines list.
fn listed(m: &Model) -> BTreeSet<&String> {
    let groups = match &m.overview.reading {
        Reading::Val { v } => v.groups.as_slice(),
        Reading::Loading | Reading::Error { .. } => &[],
    };
    let lines = groups.iter().flat_map(|g| &g.lines);
    lines.flat_map(|l| &l.cards).collect()
}

impl Program for Settings {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = Flags;
    type Slot = Slot<Hold, Ask, Stream>;
    type Sub = runtime::Sub;

    fn init(flags: Flags) -> (Model, Vec<Effect>) {
        let rows = Readings::of(&[]);
        let model = Model {
            context: flags.context,
            arriving: flags.at,
            overview: Held::loading(),
            device: Reading::Loading,
            rows,
            cards: Cards::default(),
            pairing: Pairing::Closed,
            renewal: Pressing::Idle,
            beside: BTreeMap::new(),
            following: BTreeMap::new(),
            kept: BTreeSet::new(),
            registers: Registers::Unheard,
            asks: Heard::default(),
            shell: None,
            resetting: None,
        };
        (model, Vec::new())
    }

    crate::runtime::holds_input!();

    /// The reading that says the chain trusts this key answers the person's own ask, and so does one
    /// that ends a try of a card this tab said yes to, drops that card from its line, or brings a
    /// card its tap made.
    fn sealed(m: &Model) -> Sealed {
        let pairing = match &m.pairing {
            Pairing::Asked {
                trust: Trust::Code(name) | Trust::Key(name),
                ..
            } => Some(ObjectKey(name.clone())),
            Pairing::Closed | Pairing::Open { .. } => None,
        };
        // The overview lists open cards alone and is read apart from their rows: a card is drawn once
        // both have it, and the reading that drops a tapped card from its line is an answer too.
        let listed = listed(m);
        let rows = m.rows.rows();
        let cards = rows.iter().filter_map(|r| r.card());
        let drawn = cards
            .filter(|(conv, row)| listed.contains(&card::Key::of(conv, row).reference()))
            .map(|(_, row)| row);
        let mut sealed = m.cards.sealed(|k| m.rows.card(k), drawn);
        let tapped = m.cards.tapped().map(card::Key::reference);
        let on_lines = tapped.filter(|card| listed.contains(card));
        let on_lines = on_lines.map(|card| ObjectKey(format!("line:{card}")));
        sealed.unanswered.extend(on_lines.chain(pairing));
        sealed
    }

    fn subscriptions(m: &Model) -> Listening<Hold, Ask, Stream> {
        let rows = m.rows.rows();
        let cards = m
            .cards
            .listening(rows.iter().filter_map(|r| r.card()), Hold::Card, Ask::Card);
        [
            hold(Hold::Overview, Question::Overview.path()),
            watch(Hold::Device, Local::Device),
            watch(Hold::Asks, Local::Asks),
            watch(Hold::Shell, Local::Shell),
        ]
        .into_iter()
        .chain(m.rows.listening(Hold::Rows))
        .chain(cards)
        .chain([stream(Stream::Overview, "/api/overview/events".to_owned())])
        .collect()
    }

    fn update(m: &mut Model, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Host(input) => match *input {
                Input::Context(c) => {
                    m.context = c;
                    Vec::new()
                }
                Input::Held {
                    ask,
                    reading,
                    behind,
                    ..
                } => taken(m, ask, reading, behind),
                Input::Heard { frame, .. } => moved(m, &frame),
                Input::Moved { .. }
                | Input::Kept { .. }
                | Input::Changed { .. }
                | Input::Opened { .. }
                | Input::Lost { .. }
                | Input::Answered {
                    ask: Ask::Reread, ..
                } => Vec::new(),
                Input::Answered {
                    ask: Ask::Run(act),
                    answer,
                } => answered(m, &act, answer),
                Input::Answered {
                    ask: Ask::Card(asking),
                    answer,
                } => card_answered(m, asking, answer),
            },
            Msg::Run(act) => {
                if act == Act::Renew {
                    if m.renewal == Pressing::Running {
                        return Vec::new();
                    }
                    m.renewal = Pressing::Running;
                }
                if let Some(trust) = Trust::of(&act) {
                    m.pairing = Pairing::Asked {
                        trust,
                        reply: Reply::Awaited,
                    };
                }
                vec![act.effect()]
            }
            Msg::Pairing(p) => {
                m.pairing = p;
                Vec::new()
            }
            Msg::Renewal(r) => {
                m.renewal = r;
                Vec::new()
            }
            Msg::Retry => vec![again()],
            Msg::PhoneSettings => vec![Effect::Other(AppEffect::PhoneSettings)],
            Msg::Card(key, ev) => card_acted(m, &key, ev),
            Msg::Pressed(Way::Reset { copy, .. }) => {
                m.resetting = Some(copy);
                Vec::new()
            }
            Msg::Pressed(way) => strip::outright(way),
            Msg::Reset(copy) => {
                m.resetting = None;
                strip::press(Press::Reset { copy })
            }
            Msg::Keep => {
                m.resetting = None;
                Vec::new()
            }
            Msg::Chain(chain) => strip::press(Press::Chain { chain }),
            Msg::Theme(theme) => strip::press(Press::Theme { theme }),
        }
    }

    fn view(m: &Model) -> Node<Msg> {
        let c = Chrome {
            class: "settingspage",
            title: "Settings".to_owned(),
            masthead: Masthead::Page,
            width: crate::chrome::Width::Column,
            legend: None,
            now: Vec::new(),
            shape: Shape::Lines,
        };
        let status = chrome::status(
            &m.overview.reading,
            m.overview.behind.as_ref(),
            &m.context.offsets,
            Msg::Retry,
        );
        let overview = match &m.overview.reading {
            Reading::Val { v } => Some(shown(m, v)),
            Reading::Loading | Reading::Error { .. } => None,
        };
        // Stands empty until the shell is heard, so its words arriving redraw nothing below them.
        let choices = view! { Div "settingschoices" [m.shell.as_ref().map(choices)] };
        let parts = [choices].into_iter().chain(overview);
        chrome::page(c, status, parts.chain([m.cards.shared().foot()]).collect())
    }
}

fn taken(
    m: &mut Model,
    ask: Hold,
    reading: Reading<viewtree::Answer>,
    behind: Option<prosopon::Behind>,
) -> Vec<Effect> {
    match ask {
        Hold::Overview => {
            m.overview = Held::of(reading, behind);
            m.pair();
            arrived(m)
        }
        Hold::Device => {
            m.device = read(reading);
            if m.trusted() {
                m.pairing = Pairing::Closed;
            }
            arrived(m)
        }
        // The box has registered a phone, so the overview holds another token.
        Hold::Asks => {
            let done = match read::<Asks>(reading) {
                Reading::Val { v } => m.asks.hear(v),
                Reading::Loading | Reading::Error { .. } => Vec::new(),
            };
            let registered = done
                .iter()
                .any(|done| matches!(done, runtime::Act::Register { .. }));
            registered.then(again).into_iter().collect()
        }
        // A card the box files changes which line asks for what.
        Hold::Rows(w) => {
            let was = shown_cards(m);
            m.rows.held(w, reading);
            m.pair();
            let mut effects = seen(m);
            effects.extend(followed(m));
            if shown_cards(m) != was {
                effects.push(again());
            }
            effects
        }
        Hold::Card(held) => {
            m.cards.held(held, reading);
            Vec::new()
        }
        Hold::Shell => {
            if let Reading::Val { v: Some(facts) } = read(reading) {
                m.shell = Some(facts);
            }
            Vec::new()
        }
    }
}

fn arrived(m: &mut Model) -> Vec<Effect> {
    let drawn = matches!(m.overview.reading, Reading::Val { .. })
        && matches!(m.device, Reading::Val { v: Some(_) });
    match (m.arriving, drawn) {
        (Section::Device, true) => {
            m.arriving = Section::Top;
            vec![Effect::Focus {
                field: FIRST_CONTROL.to_owned(),
            }]
        }
        (Section::Top, _) | (Section::Device, false) => Vec::new(),
    }
}

fn moved(m: &mut Model, frame: &str) -> Vec<Effect> {
    let Ok(wire::OverviewFrame { digest }) = prodrome_json::from_str(frame) else {
        return Vec::new();
    };
    let now = Registers::Digest(digest);
    let was = std::mem::replace(&mut m.registers, now.clone());
    if matches!(was, Registers::Digest(_)) && was != now {
        vec![again()]
    } else {
        Vec::new()
    }
}

fn again() -> Effect {
    Effect::Again {
        ask: Ask::Reread,
        path: Question::Overview.path(),
    }
}

fn focused(id: &str) -> String {
    Place::Conversation {
        id,
        focus: true,
        at: None,
    }
    .href()
}

fn shown(m: &Model, o: &Overview) -> Node<Msg> {
    let device = match &m.device {
        Reading::Val { v: Some(d) } => Some(d),
        Reading::Val { v: None } | Reading::Loading | Reading::Error { .. } => None,
    };
    let here = view! { Div "settingshere" [device.map(|d| vec![view! { H2 ["This device"] }, self::device(m, d)])] };
    let first = matches!(
        device,
        Some(ThisDevice {
            signing: Signing::Keyed {
                standing: KeyStanding::Untrusted,
                ..
            },
            ..
        })
    );
    let (before, after) = if first {
        (Some(here), None)
    } else {
        (None, Some(here))
    };
    let ask = match m.context.gate {
        Gate::Writes | Gate::Reads => Some(
            view! { A "act act-ask" {Href => focused(&o.ask)} ["Ask to add or change anything"] },
        ),
        Gate::Views => None,
    };
    let phone = device.and_then(|d| Notice::of(&o.push, &d.app, &d.signing));
    let groups = o
        .groups
        .iter()
        .filter(|g| !g.lines.is_empty() || (g.group == Group::Notifications && phone.is_some()));
    // The parts above the body keep their slots, so the cards in it are never drawn anew.
    view! { Div "settingsview" [
        slot(before),
        view! { Div "settingsask" [ask] },
        slot(match &m.rows.proposals {
            Reading::Error { e } => Some(para("settingshealth settingshealth-failing settingscards", format!("The Inbox's cards could not be read: {e}"))),
            Reading::Loading | Reading::Val { .. } if matches!(m.rows.reply(), crate::waiting::Reply::Asking) => Some(para("settingsmeta settingscards", "The Inbox's cards are on their way.")),
            Reading::Loading | Reading::Val { .. } => None,
        }),
        slot(offered(m, o)),
        view! { Div "settingsbody" => groups.map(|g| {
            let phone = phone.filter(|_| g.group == Group::Notifications);
            // On this phone itself, what its app says now outranks what the box last heard of it.
            let own = device
                .filter(|_| g.group == Group::Notifications)
                .and_then(|d| d.signing.key())
                .map(|key| format!("{}{key}", OverviewLine::PHONE));
            (key(g.group).to_owned(), group(m, g, own.as_deref(), phone.map(|n| phone_line(m, o, n))))
        }) },
        after,
    ] }
}

/// What a person did on a card, where the card is still among the rows.
fn card_acted(m: &mut Model, key: &card::Key, ev: card::Ev) -> Vec<Effect> {
    let Some(row) = row_of(&m.rows.rows(), key).cloned() else {
        return Vec::new();
    };
    let value = m.value_of(key);
    let outs = m.cards.update(key, &row, ev, value);
    m.kept
        .extend(outs.iter().filter_map(card::Out::kept).cloned());
    granted(m, key);
    out(outs)
}

/// A refusal is said in its words, a conversation begun is gone to, and the overview is asked
/// again after the acts that move it. An ask to trust this device that got no answer is left
/// standing to be asked again; one the box took waits for the chain to say the key is trusted.
fn card_answered(m: &mut Model, asking: card::Asking, answer: Answer) -> Vec<Effect> {
    let readings = &m.rows;
    let mut effects = out(m.cards.asked(asking, answer, |k| readings.card(k)));
    effects.extend(followed(m));
    effects
}

fn refused(words: String) -> Effect {
    Effect::Toast {
        words,
        kind: ToastKind::Error,
    }
}

fn answered(m: &mut Model, act: &Act, answer: Answer) -> Vec<Effect> {
    if *act == Act::Renew {
        m.renewal = Pressing::Idle;
    }
    match answer {
        Answer::Unreached => match act {
            Act::Pair { .. } | Act::AskTrust { .. } => {
                m.pairing.lost();
                Vec::new()
            }
            Act::Renew | Act::Replace { .. } | Act::Register { .. } => vec![refused(NO_ANSWER.to_owned()), again()],
            Act::Begin { .. } => vec![refused(NO_ANSWER.to_owned())],
        },
        Answer::Refused { words, .. } if matches!(act, Act::Pair { .. }) => {
            m.pairing.refused(&words);
            Vec::new()
        }
        Answer::Refused { words, .. } => {
            let said = refused(words);
            match act {
                Act::AskTrust { .. } => {
                    m.pairing.dropped();
                    vec![said, again()]
                }
                Act::Renew | Act::Replace { .. } | Act::Register { .. } => vec![said, again()],
                Act::Begin { .. } | Act::Pair { .. } => vec![said],
            }
        }
        Answer::Done { body } => match act {
            Act::Begin { .. } => vec![match prosopon::answered::<runtime::Sealed>(Answer::Done { body }) {
                Ok(runtime::Sealed { conversation, line: _ }) => Effect::Go {
                    href: focused(&conversation),
                },
                Err(words) => refused(words),
            }],
            Act::Pair { .. } => vec![Effect::Other(AppEffect::Sync)],
            Act::AskTrust { .. } => vec![again()],
            Act::Renew => {
                m.pairing = Pairing::Closed;
                vec![again()]
            }
            Act::Replace { .. } => vec![Effect::Toast {
                words: "The card for the new value comes to this line; the old one stays until you store it.".to_owned(),
                kind: ToastKind::Info,
            }],
            // The line reads the ask itself, waiting and refused.
            Act::Register { .. } => Vec::new(),
        },
    }
}

fn key(g: Group) -> &'static str {
    match g {
        Group::Storage => "storage",
        Group::Mail => "mail",
        Group::Calendar => "calendar",
        Group::Drive => "drive",
        Group::Models => "models",
        Group::Notifications => "notifications",
        Group::Coding => "coding",
        Group::Plugins => "plugins",
        Group::Box => "box",
    }
}

fn title(g: Group) -> &'static str {
    match g {
        Group::Storage => "Storage",
        Group::Mail => "Mail",
        Group::Calendar => "Calendar",
        Group::Drive => "Drive",
        Group::Models => "Models",
        Group::Notifications => "Notifications",
        Group::Coding => "Coding sessions",
        Group::Plugins => "Other connections",
        Group::Box => "This box",
    }
}

fn open_cards(rows: &[Row<'_>]) -> Vec<(String, card::Key)> {
    rows.iter()
        .filter_map(|r| r.card())
        .map(|(id, row)| (id.to_owned(), card::Key::of(id, row)))
        .collect()
}

fn row_of<'a>(rows: &[Row<'a>], key: &card::Key) -> Option<&'a ProposalRow> {
    rows.iter().find_map(|r| match r {
        Row::Card(_, c, drawn) if card::Key::of(c.id, &drawn.row) == *key => Some(&drawn.row),
        Row::Card(..) | Row::Unresolved(_) => None,
    })
}

/// Every card the page reads, each whole: a change to one can change its line, so the overview
/// is asked again.
fn shown_cards(m: &Model) -> Vec<(String, ProposalRow)> {
    m.rows
        .cards
        .iter()
        .flat_map(|(id, read)| match read {
            Reading::Val { v } => v
                .proposals
                .iter()
                .map(|p| (id.clone(), p.row.clone()))
                .collect(),
            Reading::Loading | Reading::Error { .. } => Vec::new(),
        })
        .collect()
}

fn seen(m: &mut Model) -> Vec<Effect> {
    let readings = &m.rows;
    out(m.cards.settled(|k| readings.card(k)))
}

fn out(outs: Vec<card::Out>) -> Vec<Effect> {
    card::effects(outs, Ask::Card).0
}

/// What the rows let follow: a link sent again once its grant is performed, and the value of each
/// link whose card asks no more, or is no longer among its conversation's, forgotten.
fn followed(m: &mut Model) -> Vec<Effect> {
    let mut effects = out(performed(m));
    let rows = &m.rows;
    let over: Vec<card::Key> = m
        .kept
        .extract_if(.., |link| rows.asks(link) == Some(false))
        .collect();
    effects.extend(
        over.iter()
            .map(|link| Effect::Other(AppEffect::ForgetSecret { kept: link.print() })),
    );
    effects
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    SignIn,
    Link,
    Grant,
    Other,
}

fn kind(row: &ProposalRow) -> Kind {
    use suzatary_inbox::wire::inbox::ProposedAct;
    match &row.act {
        ProposedAct::SignIn { .. } | ProposedAct::SignInCode { .. } => Kind::SignIn,
        ProposedAct::Secret { .. } => Kind::Link,
        ProposedAct::Grant { .. } => Kind::Grant,
        ProposedAct::Email { .. }
        | ProposedAct::Forward { .. }
        | ProposedAct::Changes { .. }
        | ProposedAct::Auth { .. }
        | ProposedAct::AuthSend { .. }
        | ProposedAct::AuthCalendar { .. }
        | ProposedAct::Web { .. }
        | ProposedAct::Patch { .. }
        | ProposedAct::Drive { .. }
        | ProposedAct::CodingSession { .. }
        | ProposedAct::Afresh { .. }
        | ProposedAct::Noise { .. }
        | ProposedAct::Restore { .. }
        | ProposedAct::Device { .. }
        | ProposedAct::UnlockStore { .. }
        | ProposedAct::Erase { .. }
        | ProposedAct::Retract { .. }
        | ProposedAct::AuthCode { .. }
        | ProposedAct::CalendarEvent { .. }
        | ProposedAct::Connect { .. }
        | ProposedAct::Disconnect { .. }
        | ProposedAct::Remember { .. }
        | ProposedAct::Consolidate { .. }
        | ProposedAct::Decision { .. } => Kind::Other,
    }
}

fn allowing<'a>(rows: &[&'a ProposalRow]) -> Option<(&'a ProposalRow, &'a ProposalRow)> {
    let open = |k| {
        rows.iter()
            .copied()
            .find(|r| kind(r) == k && r.state.asks())
    };
    open(Kind::Link).zip(open(Kind::Grant))
}

/// Remembers the link of a grant that the person said yes to, whose line may name it no more once the grant is performed.
fn granted(m: &mut Model, key: &card::Key) {
    if m.cards.tapped().any(|tapped| tapped == key)
        && m.rows.card(key).is_some_and(|r| kind(r) == Kind::Grant)
        && let Some(link) = m.beside.remove(key)
    {
        m.following.insert(key.clone(), link);
    }
}

/// Sends the link again, once, with the link the tab kept, for each grant the rows say is
/// performed: the overview the box answers after it no longer names the link.
fn performed(m: &mut Model) -> Vec<card::Out> {
    let done: Vec<card::Key> = m
        .following
        .keys()
        .filter(|grant| {
            m.rows
                .card(grant)
                .is_some_and(|r| kind(r) == Kind::Grant && !r.state.asks())
        })
        .cloned()
        .collect();
    let Model {
        following,
        rows,
        kept,
        cards,
        ..
    } = m;
    done.into_iter()
        .filter_map(|grant| following.remove(&grant))
        .filter_map(|link| match rows.card(&link) {
            Some(asked) if kind(asked) == Kind::Link && asked.state.asks() => {
                kept.remove(&link);
                Some(cards.resend(&link, asked))
            }
            Some(_) | None => None,
        })
        .collect()
}

impl Model {
    fn trusted(&self) -> bool {
        matches!(
            self.device,
            Reading::Val {
                v: Some(ThisDevice {
                    signing: Signing::Keyed {
                        standing: KeyStanding::Trusted,
                        ..
                    },
                    ..
                })
            }
        )
    }

    /// A plugin's credential may be refused until its address is allowed, and is then sent again;
    /// every other value is sent once.
    fn value_of(&self, card: &card::Key) -> card::Value {
        let Reading::Val { v } = &self.overview.reading else {
            return card::Value::Once;
        };
        let asked = card.reference();
        if v.groups
            .iter()
            .flat_map(|g| &g.lines)
            .any(|l| l.is_credential() && l.cards.contains(&asked))
        {
            card::Value::Again
        } else {
            card::Value::Once
        }
    }

    fn pair(&mut self) {
        let Reading::Val { v } = &self.overview.reading else {
            return;
        };
        let rows = self.rows.rows();
        let open = open_cards(&rows);
        for line in v.groups.iter().flat_map(|g| &g.lines) {
            let keys: Vec<&card::Key> = line
                .cards
                .iter()
                .filter_map(|c| {
                    open.iter()
                        .find(|(_, k)| k.reference() == *c)
                        .map(|(_, k)| k)
                })
                .collect();
            let of = |want: Kind| {
                keys.iter().copied().find(|k| {
                    self.rows
                        .card(k)
                        .is_some_and(|r| kind(r) == want && r.state.asks())
                })
            };
            if let (Some(grant), Some(link)) = (of(Kind::Grant), of(Kind::Link)) {
                self.beside.insert(grant.clone(), link.clone());
            }
        }
    }
}

static NO_TITLES: crate::named::Titles = crate::named::Titles::new();

fn line_cards(m: &Model, l: &OverviewLine) -> Vec<(String, Node<Msg>)> {
    let rows = m.rows.rows();
    let cards: Vec<(&str, &ProposalRow)> = l
        .cards
        .iter()
        .filter_map(|c| {
            rows.iter()
                .filter_map(|r| r.card())
                .find(|(id, row)| card::Key::of(id, row).reference() == *c)
        })
        .collect();
    let bare: Vec<_> = cards.iter().map(|(_, r)| *r).collect();
    let pair = allowing(&bare);
    let drawn = |conversation, row| Drawn {
        conversation,
        row,
        placed: Placed::Settings,
        reach: &m.context.reach,
        offsets: &m.context.offsets,
        names: crate::named::Names::of(&NO_TITLES, None),
        opened: false,
    };
    cards
        .iter()
        .filter(|(_, r)| pair.is_none_or(|(_, grant)| r.index != grant.index))
        .map(|&(conversation, row)| {
            let within = match pair {
                Some((link, grant)) if link.index == row.index => {
                    vec![view! { Div "proposalallow" [m.cards.view(drawn(conversation, grant), Vec::new(), Msg::Card)] }]
                }
                Some(_) | None => Vec::new(),
            };
            (
                format!("card:{}", card::Key::of(conversation, row).reference()),
                m.cards.view(drawn(conversation, row), within, Msg::Card),
            )
        })
        .collect()
}

fn cause(g: Group, c: Failure) -> &'static str {
    match c {
        Failure::Revoked { .. } => " Its link was changed or revoked, so store the new one.",
        Failure::NeedsLogin => " Sign in again.",
        Failure::NeedsAdministrator => {
            " An administrator of its organisation must approve the app; signing in again does not help."
        }
        Failure::Unresolved => " A secret it reads is stored nowhere: set it.",
        Failure::KeyRefused => " Its key was refused: the card below connects it again.",
        Failure::Limited(_) => {
            " The limit ends by itself, and the box asks the model nothing until then."
        }
        Failure::Unusable => " The link stored for it is not one the box sends: set it again.",
        Failure::Unreachable => match g {
            Group::Calendar | Group::Plugins => " Check the link and set it again.",
            Group::Storage
            | Group::Mail
            | Group::Drive
            | Group::Models
            | Group::Notifications
            | Group::Coding
            | Group::Box => " The box tries again.",
        },
        Failure::Held { .. } | Failure::Unclassified => "",
    }
}

fn and(xs: &[String]) -> String {
    match xs {
        [rest @ .., last] if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => xs.concat(),
    }
}

fn health<'a>(
    g: Group,
    s: &'a Standing,
    at: &dyn Fn(&str) -> String,
) -> Option<(bool, String, Option<&'a str>)> {
    let words = match s {
        Standing::Kept => return None,
        Standing::Synced { at: t } => format!("Synced {}.", at(t)),
        Standing::Answered { at: t } => format!("Answered {}.", at(t)),
        Standing::Used { at: t } => format!("Last used {}.", at(t)),
        Standing::Unobserved => "Nothing has checked it yet.".to_owned(),
        Standing::Ready => "Ready. No delivery is recorded yet.".to_owned(),
        Standing::Locked => {
            "The secret store is locked, so whether it is stored is not known.".to_owned()
        }
        Standing::StoreFailed => "The secret store could not answer.".to_owned(),
        Standing::Unreadable { words } => {
            format!("{}.", suzatary_base::spelling::capitalised(words))
        }
        Standing::ByHand { why, command, .. } => {
            return Some((
                s.asks(),
                format!("Set up at a terminal on the box: {why}."),
                Some(command),
            ));
        }
        Standing::Failing {
            since,
            class,
            words,
            at: tried,
        } => {
            let (since, last) = (at(since), at(tried));
            let tried = if last == since {
                String::new()
            } else {
                format!(" (last tried {last})")
            };
            format!("Failing since {since}: {words}{tried}.{}", cause(g, *class))
        }
        Standing::Missing { what } => format!("Needs {}.", and(what)),
    };
    Some((s.asks(), words, None))
}

/// `11:32 on 2026-09-04` on the owner's clock; one that does not parse is said as written.
fn line(m: &Model, g: Group, l: &OverviewLine) -> Node<Msg> {
    let said = health(g, &l.standing, &|t| when(&m.context.offsets, t));
    let (asks, words, command) = said.map_or((false, None, None), |(a, w, c)| (a, Some(w), c));
    let (line, health) = if asks {
        (
            "settingsline settingsline-failing",
            "settingshealth settingshealth-failing",
        )
    } else {
        ("settingsline", "settingshealth")
    };
    // Fixed keys, so a card arriving or leaving moves no other part.
    let head = [
        Some(("label", view! { H3 [l.label.as_str()] })),
        l.detail
            .as_ref()
            .map(|d| ("detail", view! { P "settingsmeta" [d.as_str()] })),
        words.map(|w| ("health", view! { P {Class => health} [w] })),
        command.map(|c| {
            (
                "atbox",
                disclosure(
                    "settingsatbox",
                    "How to set this up at the box",
                    view! { Code [c] },
                ),
            )
        }),
    ];
    let replaces = match m.context.gate {
        Gate::Writes => l
            .replaces
            .iter()
            .map(|r| {
                let act = Act::Replace {
                    handle: r.handle.clone(),
                };
                (
                    format!("replace:{}", r.handle),
                    button(
                        "act act-replace",
                        &format!("Replace {}", r.label),
                        Msg::Run(act),
                    ),
                )
            })
            .collect(),
        Gate::Reads | Gate::Views => Vec::new(),
    };
    let parts = head
        .into_iter()
        .flatten()
        .map(|(k, n)| (k.to_owned(), n))
        .chain(replaces)
        .chain(line_cards(m, l));
    view! { Section {Class => line, Data("group") => key(g), Data("line") => &l.key, Data("key") => &l.key} => parts }
}

/// Whether this phone gets notifications, with the one tap that mends it where a tap does.
fn phone_line(m: &Model, o: &Overview, notice: Notice<'_>) -> Node<Msg> {
    let health = match notice {
        Notice::Gets => "settingshealth",
        Notice::NoPlugin
        | Notice::NoSender
        | Notice::NoKey
        | Notice::Update
        | Notice::Refused
        | Notice::Untrusted
        | Notice::Reads
        | Notice::CannotSign
        | Notice::Awaited
        | Notice::Denied(_)
        | Notice::Register(_) => "settingshealth settingshealth-failing",
    };
    let tap = match notice {
        Notice::Refused => Some(button(
            "act act-phonesettings",
            "Open phone settings",
            Msg::PhoneSettings,
        )),
        Notice::Register(digest) => {
            let register = || {
                let act = Act::Register {
                    digest: digest.to_owned(),
                };
                button("act act-register", "Register this phone", Msg::Run(act))
            };
            match m.asks.about(&runtime::Act::Register {
                digest: digest.to_owned(),
            }) {
                Pending::Quiet => Some(register()),
                Pending::Waiting => {
                    return view! { Section "settingsline" {Data("line") => "thisphone"} [
                        view! { P {Class => "settingshealth"} [inline_wait(), "Registering this phone."] },
                    ] };
                }
                Pending::Refused { e } => {
                    Some(view! { Div "settingsrefused" [para("problem", e), register()] })
                }
            }
        }
        Notice::NoSender => match m.context.gate {
            Gate::Writes => o
                .offers
                .iter()
                .find(|x| x.group == Group::Notifications)
                .map(|x| {
                    let act = Act::Begin {
                        template: x.template.clone(),
                        title: x.title.clone(),
                    };
                    button("act act-sender", "Add the sender", Msg::Run(act))
                }),
            Gate::Reads | Gate::Views => None,
        },
        Notice::Gets
        | Notice::NoPlugin
        | Notice::NoKey
        | Notice::Update
        | Notice::Untrusted
        | Notice::Reads
        | Notice::CannotSign
        | Notice::Awaited
        | Notice::Denied(_) => None,
    };
    view! { Section "settingsline" {Data("line") => "thisphone"} [
        view! { P {Class => health} [notice.sentence()] },
        slot(tap),
    ] }
}

fn group(m: &Model, g: &OverviewGroup, own: Option<&str>, phone: Option<Node<Msg>>) -> Node<Msg> {
    let signs_in = g.group == Group::Models
        && g.lines.iter().any(|l| {
            let rows = m.rows.rows();
            l.cards.iter().any(|c| {
                rows.iter().filter_map(|r| r.card()).any(|(id, row)| {
                    card::Key::of(id, row).reference() == *c && kind(row) == Kind::SignIn
                })
            })
        });
    let unanswered = view! { P "settingshealth settingshealth-failing settingsunanswered" ["No model answers on this box yet. Connect one:"] };
    let head = [
        Some(("title", view! { H2 [title(g.group)] })),
        signs_in.then_some(("unanswered", unanswered)),
    ];
    let lines = g
        .lines
        .iter()
        .filter(|l| own != Some(l.key.as_str()))
        .map(|l| (format!("line:{}", l.key), line(m, g.group, l)));
    let phone = phone.map(|n| ("thisphone".to_owned(), n));
    view! { Section "settingsgroup" {Data("group") => key(g.group)} => head.into_iter().flatten().map(|(k, n)| (k.to_owned(), n)).chain(lines).chain(phone) }
}

fn offer(m: &Model, x: &Offer) -> Node<Msg> {
    let act = Act::Begin {
        template: x.template.clone(),
        title: x.title.clone(),
    };
    match m.context.gate {
        Gate::Writes => button(
            &format!("act settingsoffer settingsoffer-{}", x.template),
            &suzatary_base::spelling::capitalised(&x.title),
            Msg::Run(act),
        ),
        Gate::Reads | Gate::Views => para(
            "settingsmeta settingsoffer",
            suzatary_base::spelling::capitalised(&x.title),
        ),
    }
}

fn offered(m: &Model, o: &Overview) -> Option<Node<Msg>> {
    let mut groups: Vec<(Group, Vec<&Offer>)> = Vec::new();
    for x in &o.offers {
        match groups.last_mut() {
            Some((g, xs)) if *g == x.group => xs.push(x),
            Some(_) | None => groups.push((x.group, vec![x])),
        }
    }
    let each = |(g, xs): (Group, Vec<&Offer>)| view! { Div "settingsoffers" {Data("group") => key(g)} [view! { H3 [title(g)] }, xs.into_iter().map(|x| offer(m, x)).collect::<Vec<_>>()] };
    (!groups.is_empty()).then(|| {
        view! { Section "settingsoffered" [
            view! { H2 ["Connect an account"] },
            para("settingsmeta", "Tap one: a conversation opens and says each step."),
            groups.into_iter().map(each).collect::<Vec<_>>(),
        ] }
    })
}

fn said(s: &Signing) -> String {
    let short = |k: &str| suzatary_base::spelling::shorten(k, 12).to_owned();
    match s {
        Signing::Unheard => "This device has not read whom the box trusts yet.".to_owned(),
        Signing::Reads => "This login only reads, so this device signs nothing.".to_owned(),
        Signing::Unsupported { e } => {
            format!("This browser cannot sign ({e}), so the box refuses what it writes.")
        }
        Signing::Unreadable { e } => format!(
            "This device cannot sign: {e}, so no other is made over it. A new key, once trusted, writes again."
        ),
        Signing::Keyed { key, standing } => {
            let key = short(key);
            match standing {
                KeyStanding::Trusted => {
                    format!("This device signs with the key {key}…, which the chain trusts.")
                }
                KeyStanding::Revoked => format!(
                    "This device's key {key}… was revoked: nothing it writes is taken. A new key, once trusted, writes again; what the box refused of the old one's stays refused."
                ),
                KeyStanding::Untrusted => format!(
                    "This device's key {key}… is not trusted yet. Trust it with the code that suzatary device pair prints at the box, or ask, then tap the card in the Inbox on a trusted device."
                ),
            }
        }
    }
}

fn code(code: String) -> Msg {
    Msg::Pairing(Pairing::Open {
        code,
        said: Refusal::default(),
    })
}

/// The act a typed code is good for: none while nothing is typed.
fn trusts(typed: &str) -> Option<Msg> {
    (!typed.trim().is_empty()).then(|| {
        Msg::Run(Act::Pair {
            code: typed.to_owned(),
        })
    })
}

fn pairing(m: &Model) -> Node<Msg> {
    match &m.pairing {
        Pairing::Closed => {
            view! { Div "pairing" [leading("act act-pair", "Enter the code from the box", code(String::new()))] }
        }
        Pairing::Open { code: typed, said } => view! { Div "pairing" [
            para("settingsmeta", "At the box, run suzatary device pair, then type the code it prints. It works once, for 10 minutes."),
            form::submits(
                &components::Field::new(FIRST_CONTROL, "The code from the box", form::CODE, typed)
                    .prompt("BCDF-GHJK")
                    .said(said.said()),
                typed,
                code,
                trusts(typed),
            ),
            view! { Button "act act-paircode" {Type => "button", Disabled => trusts(typed).is_none()} @click(Msg::Run(Act::Pair { code: typed.clone() })) ["Trust this device"] },
            button("act act-cancelpair", "Cancel", Msg::Pairing(Pairing::Closed)),
        ] },
        Pairing::Asked { trust, reply } => {
            let line = match (trust, reply) {
                (Trust::Code(_), Reply::Awaited) => para_wait("Trusting this device…"),
                (Trust::Key(_), Reply::Awaited) => {
                    para_wait("Waiting for a trusted device to tap the card in the Inbox.")
                }
                (Trust::Code(_) | Trust::Key(_), Reply::Lost) => para(
                    "settingsmeta settingsasked",
                    "No answer came from the box, which may have taken the ask. Asking again is safe.",
                ),
            };
            let again = matches!(reply, Reply::Lost)
                .then(|| button("act act-askagain", "Ask again", Msg::Run(trust.act())));
            // A card and a code are two ways to one trust: the code stays on offer beside a card's ask.
            let code = matches!(trust, Trust::Key(_)).then(|| {
                leading(
                    "act act-pair",
                    "Enter the code from the box",
                    code(String::new()),
                )
            });
            view! { Div "pairing" [line, again, code] }
        }
    }
}

fn para_wait(words: &str) -> Node<Msg> {
    view! { P "settingsmeta settingsasked" [crate::chrome::inline_wait(), words] }
}

fn leading(class: &str, label: &str, msg: Msg) -> Node<Msg> {
    view! { Button {Type => "button", Class => class.to_owned(), Data("field") => FIRST_CONTROL} @click(msg) [label] }
}

/// The button for a new key, which asks first and is busy while the key is made. `first` makes it the
/// device section's first control, so a link can focus it.
fn renewal(m: &Model, first: bool, label: &str) -> Node<Msg> {
    match m.renewal {
        Pressing::Idle if first => {
            leading("act act-renewkey", label, Msg::Renewal(Pressing::Asking))
        }
        Pressing::Idle => button("act act-renewkey", label, Msg::Renewal(Pressing::Asking)),
        Pressing::Asking => view! { Div "renewask" [
            view! { Div "proposalconfirm" ["Make a new key for this device? The new key must be trusted again before this device writes; until then its changes wait here."] },
            view! { Div "answers" [
                view! { Button "act act-renewkey confirming" {Type => "button"} @click(Msg::Run(Act::Renew)) ["Make a new key"] },
                button("act act-keep", "Keep this key", Msg::Renewal(Pressing::Idle)),
            ] },
        ] },
        Pressing::Running => view! { Div "renewask" [
            view! { Button "act act-renewkey" {Type => "button", Disabled => true} [crate::chrome::inline_wait(), "Making a new key…"] },
        ] },
    }
}

fn left_out(all: &[LeftOut]) -> Node<Msg> {
    let line = |l: &LeftOut| {
        let resting = (!l.resting.is_empty()).then(|| {
            format!(
                " Resting on it, and left out too: {}.",
                l.resting.join(", ")
            )
        });
        view! { Li [view! { Code [l.name.as_str()] }, format!(" {}.", l.why.trim_end_matches('.')), resting] }
    };
    disclosure(
        "settingsleftout",
        format!("For a developer: what this device left out ({})", all.len()),
        view! { Ul "settingsmeta" => all.iter().map(|l| (format!("{}:{}", l.name, l.why), line(l))) },
    )
}

/// What the strip's panel lists of this device, and the line to the box where it holds.
fn elsewhere(m: &Model, facts: &Facts) -> Node<Msg> {
    let things: Elsewhere = facts.things().collect();
    let line = match (facts.link.live(), things.rows().next()) {
        (Live::On, None) => Some(format!("Connected to the box. {}", strip::NOTHING)),
        (Live::On, Some(_)) => Some("Connected to the box.".to_owned()),
        // The line is a row of its own.
        (Live::Off | Live::Unknown, _) => None,
    };
    let line = line.map(|words| ("line".to_owned(), para("settingsmeta", words)));
    let rows = things.rows().map(|t| {
        let asked = m.resetting.as_deref();
        let node = strip::standing(t, asked, Msg::Pressed, Msg::Reset, Msg::Keep);
        (t.key.clone(), node)
    });
    view! { Div "elsewheres" => line.into_iter().chain(rows) }
}

/// What this tab shows, and how: no record of the box's holds either.
fn choices(facts: &Facts) -> Vec<Node<Msg>> {
    let chain = (facts.served.len() > 1).then(|| {
        let served = facts.served.iter();
        choice(
            "Which list",
            &Chosen::Required(facts.chain.clone()),
            served.map(|c| (c.clone(), suzatary_base::chains::spoken(c).into())),
            |c| Go::Act(Msg::Chain(c.clone())),
        )
    });
    let theme = choice(
        "Theme",
        &Chosen::Required(facts.theme),
        [
            (Theme::Auto, "System".into()),
            (Theme::Light, "Light".into()),
            (Theme::Dark, "Dark".into()),
        ],
        |t| Go::Act(Msg::Theme(*t)),
    );
    let titled = |words: &'static str, choice: Node<Msg>| {
        let said = view! { Span "settingschoicesaid" [words] };
        view! { Div "settingschoice" [said, choice] }
    };
    let chain = chain.map(|c| titled("Which list", c));
    chain.into_iter().chain([titled("Theme", theme)]).collect()
}

fn device(m: &Model, d: &ThisDevice) -> Node<Msg> {
    let mb = |bytes: f64| format!("{:.1} MB", bytes / (1024.0 * 1024.0));
    let pieces = suzatary_base::spelling::plural(d.usage.count, "piece", "pieces");
    let persist = match d.persist {
        Persist::Granted => "Storage is persistent: the browser will not evict it under pressure.",
        Persist::Denied => "Storage is best-effort: the browser may evict it under pressure.",
        Persist::Unsupported => "This browser cannot make storage persistent.",
    };
    let run = |class, label, act: Act| button(class, label, Msg::Run(act));
    let renew = |label| renewal(m, false, label);
    let first_renew = |label| renewal(m, true, label);
    let (key, acts) = match &d.signing {
        Signing::Keyed {
            key,
            standing: KeyStanding::Untrusted,
        } => {
            let ask = run(
                "act act-asktrust",
                "Ask to trust this device",
                Act::AskTrust { key: key.clone() },
            );
            (
                key.as_str(),
                [
                    Some(("pairing", pairing(m))),
                    (!matches!(m.pairing, Pairing::Asked { .. })).then_some(("asktrust", ask)),
                    Some(("renewkey", renew("Use a new key on this device"))),
                ]
                .into_iter()
                .flatten()
                .collect(),
            )
        }
        Signing::Keyed {
            key,
            standing: KeyStanding::Trusted,
        } => (
            key.as_str(),
            vec![(
                "renewkey",
                first_renew("Use a new key on this device (it must be trusted again)"),
            )],
        ),
        Signing::Keyed {
            key,
            standing: KeyStanding::Revoked,
        } => (
            key.as_str(),
            vec![("renewkey", first_renew("Use a new key on this device"))],
        ),
        Signing::Unreadable { .. } => (
            "",
            vec![("renewkey", first_renew("Use a new key on this device"))],
        ),
        Signing::Unheard | Signing::Reads | Signing::Unsupported { .. } => ("", Vec::new()),
    };
    let kept = format!(
        "Rendered text kept here: {} of {} ({} {pieces}).",
        mb(d.usage.bytes),
        mb(d.budget),
        d.usage.count
    );
    let scan = PairLink::of(&d.host).map(|link| {
        view! { Div "settingspair" [para("settingsmeta", "Scan this with a phone's camera to point the Suzatary app at this box."), part("pairqr", &link.qr())] }
    });
    // Keyed, so a line added above the buttons does not move the pressed button's identity onto its neighbour.
    let head = [
        m.shell.as_ref().map(|f| ("elsewhere", elsewhere(m, f))),
        Some(("kept", para("settingsmeta", kept))),
        Some(("persist", para("settingsmeta", persist))),
        scan.map(|n| ("scan", n)),
        Some((
            "key",
            view! { P "settingsmeta settingskey" {Data("key") => key} [said(&d.signing)] },
        )),
        (!d.left_out.is_empty()).then(|| ("leftout", left_out(&d.left_out))),
    ];
    view! { Section "settingsdevice" => head.into_iter().flatten().chain(acts).map(|(k, n)| (k.to_owned(), n)) }
}

impl crate::shared::Shares for Settings {
    fn shared(m: &mut Model) -> &mut crate::shared::Shared {
        m.cards.shared_mut()
    }

    fn unheard(m: &Model) -> &crate::shared::Shared {
        m.cards.shared()
    }

    /// The box's answer to a tap asks the overview again, since a tap moves the health of its line.
    fn heard(m: &mut Model, spoken: crate::shared::Heard) -> Vec<Effect> {
        let was = m.cards.shared().answered();
        m.cards.shared_mut().heard(spoken);
        let answered = m.cards.shared().answered() > was;
        answered.then(again).into_iter().collect()
    }
}
