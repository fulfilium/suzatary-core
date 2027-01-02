//! One conversation, on its page or in the panel beside another page.

use crate::erasure;
use crate::part::Mark;
use prodrome_json::FromJson;
use prosopon::ToastKind;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;
use suzatary_base::conversation_id::DEFAULT;

use suzatary_api::wire::Frame;
use suzatary_base::reference::{Reference, mentions};
use suzatary_conversations::secretary::store::ConversationState;
use suzatary_held::held_value::described;
use suzatary_lines::secretary::skew::Skew;
use suzatary_memory::secretary::erasure::ErasureList;
use suzatary_topics::secretary::rounds::{About, Grouped, Round};
use suzatary_topics::wire::topics::{
    Attempt, ConversationPayload, Doing, ProposalRow, Receipt, Ruling, Speaker, TurnGone, TurnRow,
    VerbOutcome, Waiting,
};
use ts_rs::TS;
use viewtree::Attr::{
    AriaLabel, Class, Data, Disabled, Hidden, Href, Tabindex, Title, Type, Unfinished,
};
use viewtree::kit::Reading;
use viewtree::node::el;
use viewtree::state::ObjectKey;
use viewtree::{Node, Program, Sealed, Tag, view};

use crate::answer::{self, Dressable, Dressed, Worn};
pub use crate::asked::Question;
use crate::asked::{Found, Presses};
use crate::card::{self, Cards, Drawn, Placed};
use crate::chats;
use crate::chrome::{self, Chips, Chrome, Masthead, Status, link, mark, para, prose, told};
use crate::composer::{self, Composer};

use crate::named::{Known, Names};
use crate::over::{self, Lies};
use crate::part::Who;
use crate::pending::{Asks, Heard};
use crate::places::Place;
use crate::refused;
use crate::restore::{self, Ends, Restore, Restoring};
use crate::runtime::{self, Act, AppEffect, Context, Kept, Listening, Local, Reach, Window};
use crate::said;
use crate::slices::Slices;
use crate::worded::Worded;
use crate::zone;
use components::{Bubble, By, Count, Disclosure, Fold, Folds, Go, Label, Message, button};
use prosopon::{Slot, answered, frames, hold, read, stream, watch};
use viewtree::{Answer, Moment, Scroll};

const SECRETARY: &str = "Secretary";

/// How many turns the core's window holds when asked for none (its `DEFAULT_TURN_WINDOW`).
const WINDOW: u32 = 60;

#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
#[serde(tag = "type")]
#[ts(rename = "ConversationAt")]
pub enum At {
    Page {
        id: String,
        focus: bool,
        /// A search hit's turn, where the first window ends.
        at: Option<u32>,
    },
    /// The talk about the thing `about` names.
    Talk { about: String },
}

#[derive(Debug, Clone)]
enum Stands {
    Page,
    /// The secretary about one thing. About a card it is the card's own conversation, and the card
    /// stands above the talk about it.
    Talk(Option<Reference>),
}

#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "ConversationFlags")]
pub struct Flags {
    pub context: Context,
    pub at: At,
}

#[derive(Debug, Clone, PartialEq, PartialOrd, Ord, Eq)]
pub enum Hold {
    Window,
    /// A streaming block's render, by its sha.
    Block(String),
    Card(card::Held),
    Asks,
    Titles,
    Subject(String),
    Draft,
    Uploads,
    Scroll,
    Shelf,
    Rested,
    Late,
}

viewtree::kinded!(Hold: Window, Block, Card, Asks, Titles, Subject, Draft, Uploads, Scroll, Shelf, Rested, Late);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Said(Box<Spoken>),
    Regenerate,
    Stop,
    Rename { title: String },
    Forget(u64),
    Erase(String),
    Acted,
    Card(card::Asking),
    Composer(composer::Asking),
    Slice,
    Tapped,
}

viewtree::kinded!(Ask: Said, Regenerate, Stop, Rename, Forget, Erase, Acted, Card, Composer, Slice, Tapped);

/// A question as said, handed back to the composer, as an edit where it was one, if the seal fails.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Spoken {
    pub text: String,
    pub references: Vec<String>,
    pub files: Vec<String>,
    pub mode: composer::Mode,
    pub resent: Option<String>,
    /// Which press it is, by its place among this page's.
    pub press: usize,
}

impl From<&composer::Sent> for Spoken {
    fn from(sent: &composer::Sent) -> Self {
        Spoken {
            text: sent.text.clone(),
            references: sent.references.clone(),
            files: sent.files.iter().map(|f| f.id.clone()).collect(),
            mode: sent.mode.clone(),
            resent: None,
            press: 0,
        }
    }
}

impl From<Spoken> for composer::Sent {
    fn from(spoken: Spoken) -> Self {
        composer::Sent {
            text: spoken.text,
            references: spoken.references,
            files: Vec::new(),
            attachments: Vec::new(),
            mode: spoken.mode,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Ord, Eq)]
pub enum Stream {
    Conversation,
}

viewtree::kinded!(Stream: Conversation);

pub(crate) type Effect = runtime::Effect<Ask>;
pub type Input = runtime::Input<Hold, Ask, Stream>;

impl Dressable for Grouped {
    fn turns(&mut self) -> impl Iterator<Item = &mut TurnRow> {
        self.payload.turns.iter_mut()
    }
    fn proposals(&mut self) -> impl Iterator<Item = &mut ProposalRow> {
        self.payload.proposals.iter_mut()
    }
}

/// `Local::Window`.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
#[serde(tag = "type")]
pub(crate) enum Windowed {
    Read {
        #[ts(as = "Dressed<Grouped>")]
        payload: Worn<Grouped>,
        about: About,
    },
    /// Lines of it are not on this device and could not be fetched.
    NotHere { lines: u32, why: String },
    /// The device holds no line of it, and the box has not said whether it holds one.
    Unheard,
    /// The box refused a line of this device's in it, in its words: its words stand on the page
    /// that begins topics.
    Refused { why: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Landing {
    Thinking,
    Working(String, u32),
    Streaming(Vec<(String, String)>, String),
    Done,
}

impl Landing {
    /// Each block streamed so far: the hash of its source, and its source.
    fn blocks(&self) -> &[(String, String)] {
        match self {
            Landing::Streaming(blocks, _) => blocks,
            Landing::Thinking | Landing::Working(..) | Landing::Done => &[],
        }
    }

    /// A question the box holds thinks from the moment it is seen; a running round keeps its words.
    fn settle(self, s: ConversationState) -> Landing {
        match (s, self) {
            (ConversationState::Idle, _) => Landing::Done,
            (_, Landing::Done) => Landing::Thinking,
            (_, a) => a,
        }
    }

    /// A block closes only the prefix of the tail it names; any other frame changes nothing.
    fn step(self, f: Frame) -> Landing {
        match (f, self) {
            (Frame::State { state }, a) => a.settle(state),
            (Frame::Working { verb }, Landing::Working(_, n)) => Landing::Working(verb, n + 1),
            (
                Frame::Working { verb },
                Landing::Thinking | Landing::Streaming(..) | Landing::Done,
            ) => Landing::Working(verb, 1),
            (Frame::Delta { text }, Landing::Streaming(blocks, tail)) => {
                Landing::Streaming(blocks, tail + &text)
            }
            (Frame::Delta { text }, Landing::Thinking | Landing::Working(..) | Landing::Done) => {
                Landing::Streaming(Vec::new(), text)
            }
            (Frame::Block { n, sha, source }, Landing::Streaming(mut blocks, tail))
                if n == blocks.len() && tail.starts_with(&source) =>
            {
                let rest = tail[source.len()..].to_owned();
                blocks.push((sha, source));
                Landing::Streaming(blocks, rest)
            }
            (Frame::Block { .. }, a) => a,
            (Frame::Again, _) => Landing::Thinking,
            (Frame::Turn, _) => Landing::Done,
        }
    }
}

/// What the person pressed that the box's reading has not caught up with.
#[derive(Debug, Clone, Default)]
struct Pressed {
    stopping: Stopping,
    /// The lines whose erasure this tab sealed and whose turn does not read erased yet.
    erased: Vec<String>,
}

/// Whether the answer that runs has been told to stop. The Stop is kept in the tab and the box has
/// not read idle yet: until it does, a second press seals no second Stop.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Stopping {
    #[default]
    Free,
    Sealed,
}

/// Whether the box can be reached, as this page's stream last said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Connection {
    Reaching,
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Anchor {
    Newest,
    /// Questions asked whose turns are not known yet, as many as are on their way.
    Asking(u32),
    Question(usize),
    Drifted,
}

#[derive(Debug, Clone)]
enum Held {
    Loading,
    Failed(String),
    NotHere(u32, String),
    Unheard,
    /// The box refused a line of this device's in it, in its words.
    Refused(String),
    Loaded {
        grouped: Box<Grouped>,
        problem: Option<String>,
        about: About,
    },
}

#[derive(Debug, Clone)]
pub struct Model {
    context: Context,
    id: String,
    stands: Stands,
    held: Held,
    asked: Window,
    keep: bool,
    landing: Landing,
    connection: Connection,
    late: Vec<String>,
    blocks: BTreeMap<String, Reading<String>>,
    anchor: Anchor,
    held_at: Option<usize>,
    shown: Slices,
    placing: Option<Scroll>,
    restore: Restore,
    folds: Folds<Folded, FOLDS>,
    pill: bool,
    composer: Composer,
    cards: Cards,
    /// The turn a link asked for, whose cards the page opens.
    sought: Option<usize>,
    asks: Heard,
    known: Known,
    erasing: Option<usize>,
    pressed: Pressed,
    renaming: Option<String>,
    presses: Presses,
    retried: BTreeSet<String>,
    /// When the last question was sent from a page that held no window, in epoch milliseconds.
    tapped: u64,
}

/// What a fold of the conversation is about: a round's earlier attempt or its trace, by the round's
/// key, or a turn's source or "…" menu, by the turn's index.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Folded {
    Earlier(String),
    Trace(String),
    Source(usize),
    More(usize),
    /// The whole list under a turn's erase question.
    Erasing(usize),
}

impl fmt::Display for Folded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Folded::Earlier(round) => write!(f, "earlier:{round}"),
            Folded::Trace(round) => write!(f, "trace:{round}"),
            Folded::Source(turn) => write!(f, "source:{turn}"),
            Folded::More(turn) => write!(f, "more:{turn}"),
            Folded::Erasing(turn) => write!(f, "erasing:{turn}"),
        }
    }
}

impl FromStr for Folded {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, ()> {
        let turn = |n: &str| n.parse().map_err(|_| ());
        match s.split_once(':').ok_or(())? {
            ("earlier", round) => Ok(Folded::Earlier(round.to_owned())),
            ("trace", round) => Ok(Folded::Trace(round.to_owned())),
            ("source", n) => Ok(Folded::Source(turn(n)?)),
            ("more", n) => Ok(Folded::More(turn(n)?)),
            ("erasing", n) => Ok(Folded::Erasing(turn(n)?)),
            _ => Err(()),
        }
    }
}

const FOLDS: usize = 256;

#[derive(Debug, Clone)]
pub enum Msg {
    Host(Box<Input>),
    Composer(composer::Ev),
    Card(card::Key, card::Ev),
    Quote(String),
    Earlier,
    Pill,
    Stop,
    Regenerate,
    Edit,
    /// Erase pressed on a turn, or its confirm closed.
    Erasing(Option<usize>),
    Erase(usize),
    Forget(u64),
    Rename,
    Renamed(String),
    Named(Option<String>),
    Copy(String),
    Dismissed(String),
    /// Try again, on the question the box refused.
    Resend(Question),
    Flip(Folded),
}

#[derive(Debug)]
pub enum Conversation {}

impl Stands {
    fn about(&self) -> Option<&Reference> {
        match self {
            Stands::Talk(about) => about.as_ref(),
            Stands::Page => None,
        }
    }
}

fn about(m: &Model) -> Option<&Reference> {
    m.stands.about()
}

/// Whether turns stand before the window's. The first about a thing need not be the conversation's.
fn older(m: &Model, p: &ConversationPayload) -> bool {
    match about(m) {
        Some(_) => p.turns.len() < p.total,
        None => p.first > 0,
    }
}

fn subject<'a>(m: &Model, p: &'a ConversationPayload) -> Option<&'a ProposalRow> {
    if let Some(Reference::Proposal(card)) = about(m) {
        p.proposals.iter().find(|row| row.index == card.index)
    } else {
        None
    }
}

/// The conversation that holds the talk about a thing: a card's is the one it was made in.
pub(crate) fn talked_in(about: Option<&Reference>) -> String {
    if let Some(Reference::Proposal(card)) = about {
        card.conversation.to_string()
    } else {
        DEFAULT.as_str().to_owned()
    }
}

/// The register and the conversation of the secretary about `about`.
fn panel(about: Option<&Reference>) -> (String, String) {
    let named = about.map(ToString::to_string).unwrap_or_default();
    (format!("panel/{named}"), talked_in(about))
}

fn again_window(m: &Model) -> Effect {
    Effect::Other(AppEffect::AgainWindow {
        id: m.id.clone(),
        window: m.asked.clone(),
    })
}

/// The newest window holding every turn the page holds, or `older` turns further back too.
fn asking(m: &Model, older: u32) -> Window {
    let about = about(m).map(ToString::to_string);
    let Held::Loaded { grouped, .. } = &m.held else {
        return Window {
            limit: None,
            from: None,
            before: None,
            about,
        };
    };
    let p = &grouped.payload;
    let held = u32::try_from(p.turns.len()).unwrap_or(u32::MAX);
    let limit = Some(WINDOW.max(held + older));
    let first = u32::try_from(p.first).unwrap_or(u32::MAX);
    match about {
        Some(a) => Window {
            limit,
            from: None,
            before: None,
            about: Some(a),
        },
        None => Window {
            limit,
            from: Some(first.saturating_sub(older)),
            before: None,
            about: None,
        },
    }
}

fn writes(m: &Model) -> bool {
    matches!(m.context.reach, Reach::Writes)
}

fn payload(m: &Model) -> Option<&ConversationPayload> {
    match &m.held {
        Held::Loaded { grouped, .. } => Some(&grouped.payload),
        Held::Loading | Held::Failed(_) | Held::NotHere(..) | Held::Unheard | Held::Refused(_) => {
            None
        }
    }
}

fn running(m: &Model) -> bool {
    payload(m).is_some_and(|p| p.state != ConversationState::Idle)
}

fn edit(m: &mut Model) -> Vec<Effect> {
    let Some((q, line)) = again(m).and_then(|q| Some((q.clone(), line_of(m, q.index)?))) else {
        return Vec::new();
    };
    let outs = m.composer.edit(&q, line);
    composed(m, outs)
}

fn again(m: &Model) -> Option<&TurnRow> {
    let p = payload(m)?;
    if p.state != ConversationState::Idle {
        return None;
    }
    let n = p.again?;
    p.turns
        .iter()
        .find(|t| t.index == n && matches!(t.who, Speaker::Person { .. }))
}

impl Program for Conversation {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = Flags;
    type Slot = Slot<Hold, Ask, Stream>;
    type Sub = runtime::Sub;

    fn init(flags: Flags) -> (Model, Vec<Effect>) {
        let (route, id, stands, composer, focus, first) = match flags.at {
            At::Page { id, focus, at } => {
                let composer = Composer::of(&id, None);
                (
                    format!("conversation/{id}"),
                    id,
                    Stands::Page,
                    composer,
                    focus,
                    at,
                )
            }
            At::Talk { about } => {
                let about = about.parse().ok();
                let (route, id) = panel(about.as_ref());
                let composer = Composer::of(&id, about.as_ref());
                (route, id, Stands::Talk(about), composer, false, None)
            }
        };
        let mut m = Model {
            context: flags.context,
            stands,
            held: Held::Loading,
            asked: Window {
                limit: None,
                from: None,
                before: None,
                about: None,
            },
            keep: false,
            landing: Landing::Done,
            connection: Connection::Reaching,
            late: Vec::new(),
            blocks: BTreeMap::new(),
            anchor: Anchor::Newest,
            held_at: None,
            shown: Slices::default(),
            placing: None,
            restore: Restore::new(route, Ends::Newest, Vec::new()),
            folds: Folds::new(),
            pill: false,
            composer,
            cards: Cards::default(),
            sought: first.and_then(|turn| usize::try_from(turn).ok()),
            asks: Heard::default(),
            known: Known::default(),
            erasing: None,
            pressed: Pressed::default(),
            renaming: None,
            presses: Presses::default(),
            retried: BTreeSet::new(),
            tapped: 0,
            id,
        };
        m.asked = match first {
            Some(turn) => Window {
                limit: None,
                from: None,
                before: Some(turn + 1),
                about: None,
            },
            None => asking(&m, 0),
        };
        let mut effects = Vec::new();
        if focus && writes(&m) {
            effects.push(Effect::Focus {
                field: composer::FIELD.to_owned(),
            });
        }
        (m, effects)
    }

    crate::runtime::holds_input!();

    fn sealed(m: &Model) -> Sealed {
        let drawn = payload(m).into_iter().flat_map(|p| &p.proposals);
        let mut sealed = m.cards.sealed(|k| row(m, k), drawn);
        let named = |question: &Question| ObjectKey(format!("question/{}", question.name()));
        // A question that says why it has not gone is answered by those words: taken out here, they
        // show at once, where the answer's row under them would otherwise hold them back.
        let kept = kept(m);
        let coming = owed(m).into_iter().filter(|q| !kept.contains(q));
        sealed.unanswered.extend(coming.map(|q| named(&q)));
        sealed.refused.extend(ended(m).iter().map(named));
        sealed
    }

    fn subscriptions(m: &Model) -> Listening<Hold, Ask, Stream> {
        let [places, resting] = Restore::watching();
        let rendered = m.landing.blocks().iter().map(|(sha, _)| {
            hold(
                Hold::Block(sha.clone()),
                format!(
                    "/api/secretary/conversations/{}/blocks/{}",
                    prosopon::component(&m.id),
                    prosopon::component(sha)
                ),
            )
        });
        let cards = match &m.held {
            Held::Loaded { grouped, .. } => {
                let id = grouped.payload.id.as_str();
                m.cards
                    .listening(
                        grouped.payload.proposals.iter().map(|r| (id, r)),
                        Hold::Card,
                        Ask::Card,
                    )
                    .collect()
            }
            Held::Loading
            | Held::Failed(_)
            | Held::NotHere(..)
            | Held::Unheard
            | Held::Refused(_) => Vec::new(),
        };
        // Slices wait for a frame each until the rounds are drawn whole.
        let slices = (!m.shown.whole(rounds_held(m))).then(|| frames(Ask::Slice));
        [
            watch(
                Hold::Window,
                Local::Window {
                    id: m.id.clone(),
                    window: m.asked.clone(),
                },
            ),
            stream(
                Stream::Conversation,
                format!(
                    "/api/secretary/conversations/{}/stream",
                    prosopon::component(&m.id)
                ),
            ),
            watch(Hold::Asks, Local::Asks),
            watch(Hold::Scroll, Local::Scroll),
            watch(Hold::Shelf, places),
            watch(Hold::Rested, resting),
            watch(Hold::Draft, m.composer.watching()),
        ]
        .into_iter()
        .chain(rendered)
        .chain(cards)
        .chain(slices)
        .chain(Known::listening(&mentioned(m), Hold::Titles, Hold::Subject))
        .chain([
            watch(Hold::Uploads, Local::Uploads),
            watch(Hold::Late, Local::Late),
        ])
        .collect()
    }

    fn update(m: &mut Model, msg: Msg) -> Vec<Effect> {
        let mut effects = match msg {
            Msg::Host(input) => host(m, *input),
            Msg::Composer(ev) => {
                let outs = m.composer.update(ev);
                composed(m, outs)
            }
            Msg::Card(key, ev) => {
                let Some(row) = row(m, &key).cloned() else {
                    return Vec::new();
                };
                let outs = m.cards.update(&key, &row, ev, card::Value::Once);
                carded(m, outs)
            }
            Msg::Quote(text) => {
                let outs = m.composer.quote(&text);
                composed(m, outs)
            }
            Msg::Earlier => {
                m.asked = asking(m, WINDOW);
                m.keep = true;
                Vec::new()
            }
            Msg::Pill => {
                m.pill = false;
                m.anchor = Anchor::Newest;
                vec![Effect::Scroll { to: Scroll::End }]
            }
            Msg::Stop => stop(m),
            Msg::Regenerate => regenerate(m),
            Msg::Edit => edit(m),
            Msg::Erasing(turn) => {
                m.erasing = turn;
                // Each asking starts with the list shut.
                if let Some(turn) = turn {
                    m.folds.set(Folded::Erasing(turn), Fold::Shut).ok();
                }
                Vec::new()
            }
            Msg::Erase(turn) => {
                m.erasing = None;
                let Some(line) = line_of(m, turn) else {
                    return Vec::new();
                };
                m.pressed.erased.push(line.clone());
                m.folds.set(Folded::More(turn), Fold::Shut).ok();
                let mut effects = let_go(m, Doing::Erase, Some(&line));
                effects.push(Effect::Other(AppEffect::Core {
                    ask: Ask::Erase(line.clone()),
                    question: runtime::Core::Line {
                        line: runtime::Sealing::Erase {
                            conversation: m.id.clone(),
                            lines: vec![line],
                        },
                    },
                }));
                effects
            }
            Msg::Forget(fact) => vec![runtime::act(
                Ask::Forget(fact),
                Act::Forget {
                    fact: suzatary_memory::secretary::memory::FactId(fact),
                },
            )],
            Msg::Rename => {
                let stored = payload(m).map(|p| p.title.clone()).unwrap_or_default();
                m.renaming = Some(stored);
                vec![Effect::Focus {
                    field: "rename".to_owned(),
                }]
            }
            Msg::Renamed(words) => {
                if m.renaming.is_some() {
                    m.renaming = Some(words);
                }
                Vec::new()
            }
            Msg::Named(None) => {
                m.renaming = None;
                Vec::new()
            }
            Msg::Named(Some(title)) => vec![rename(m, title)],
            Msg::Copy(text) => vec![Effect::Copy { text }],
            Msg::Dismissed(line) => vec![acted(vec![line])],
            Msg::Resend(question) => resend(m, &question),
            Msg::Flip(fold) => {
                m.folds
                    .set(fold.clone(), m.folds.of(&fold, Fold::Shut).flip())
                    .ok();
                Vec::new()
            }
        };
        effects.extend(folded(m));
        effects
    }

    fn view(m: &Model) -> Node<Msg> {
        let transcript = transcript(m);
        let compose = composer::view(
            &m.composer,
            names(m),
            &m.context.reach,
            m.context.keys,
            composer::Affords {
                stop: stoppable(m),
                edit: editable(m),
            },
        )
        .map(Msg::Composer);
        let foot = m.cards.shared().foot();
        match &m.stands {
            Stands::Talk(about) => {
                let card = payload(m).and_then(|p| subject(m, p).map(|row| card(m, p, row)));
                let card = card.map(|card| view! { Div "panelcard" [card] });
                view! { Aside {Class => "panelbody", AriaLabel => "Secretary", Tabindex => "-1"} [
                    view! { Div "panelheader" {Data("head") => "panel"} [
                        panel_header(m, about.as_ref()),
                    ] },
                    card,
                    transcript,
                    foot,
                    compose,
                ] }
            }
            Stands::Page => {
                let chrome = Chrome {
                    class: "conversation",
                    title: title(m),
                    masthead: Masthead::Page,
                    width: crate::chrome::Width::Column,
                    legend: None,
                    now: vec![told(
                        "memorylink",
                        components::link("What the secretary remembers", Place::Memory.href()),
                    )],
                };
                chrome::page_headed(
                    chrome,
                    head(m),
                    Status::Quiet,
                    vec![transcript, foot, compose],
                )
            }
        }
    }
}

fn composed(m: &mut Model, outs: Vec<composer::Out>) -> Vec<Effect> {
    let (mut effects, then) = composer::effects(outs, Ask::Composer);
    for t in then {
        match t {
            composer::Then::Stop => effects.extend(stop(m)),
            composer::Then::Up => effects.extend(edit(m)),
            composer::Then::Send(sent) => effects.extend(say(m, &sent, None)),
        }
    }
    effects
}

fn rename(m: &mut Model, title: String) -> Effect {
    m.renaming = Some(title.clone());
    Effect::Other(AppEffect::Core {
        ask: Ask::Rename {
            title: title.clone(),
        },
        question: runtime::Core::Line {
            line: runtime::Sealing::Rename {
                conversation: m.id.clone(),
                title,
            },
        },
    })
}

fn say(m: &mut Model, sent: &composer::Sent, resent: Option<String>) -> Vec<Effect> {
    m.anchor = match m.anchor {
        Anchor::Asking(n) => Anchor::Asking(n + 1),
        Anchor::Newest | Anchor::Question(_) | Anchor::Drifted => Anchor::Asking(1),
    };
    let spoken = Spoken {
        resent,
        ..Spoken::from(sent)
    };
    let since = payload(m).map(|p| p.total);
    let press = m.presses.press(&sent.text, since, spoken.resent.as_deref());
    let tapped = since
        .is_none()
        .then_some(Effect::Other(AppEffect::Now { ask: Ask::Tapped }));
    // Sealed in the tab and drawn at once; the box's acceptance of the line is its answer. An edit
    // asks the question the person chose to edit again, in these words.
    let asking = runtime::Asking::of(sent);
    let line = match &sent.mode {
        composer::Mode::Asking => runtime::Sealing::Say {
            conversation: m.id.clone(),
            question: asking,
        },
        composer::Mode::Editing { question } => runtime::Sealing::Again {
            conversation: m.id.clone(),
            question: question.clone(),
            how: runtime::AskedAgain::Edit {
                // The files no upload answered in this composer are the question's own, kept.
                keeps: sent
                    .files
                    .iter()
                    .filter(|file| !asking.files.iter().any(|filed| filed.id() == file.id))
                    .map(|file| file.id.clone())
                    .collect(),
                say: asking,
            },
            seen: drawn_lines(m),
        },
    };
    tapped
        .into_iter()
        .chain([Effect::Other(AppEffect::Core {
            ask: Ask::Said(Box::new(Spoken { press, ..spoken })),
            question: runtime::Core::Line { line },
        })])
        .collect()
}

fn stop(m: &mut Model) -> Vec<Effect> {
    if stoppable(m) {
        m.pressed.stopping = Stopping::Sealed;
        let mut effects = let_go(m, Doing::Stop, None);
        effects.push(Effect::Other(AppEffect::Core {
            ask: Ask::Stop,
            question: runtime::Core::Line {
                line: runtime::Sealing::Stop {
                    conversation: m.id.clone(),
                },
            },
        }));
        effects
    } else {
        Vec::new()
    }
}

fn stoppable(m: &Model) -> bool {
    writes(m) && running(m) && m.pressed.stopping == Stopping::Free && !unsent(m)
}

fn editable(m: &Model) -> bool {
    writes(m) && again(m).is_some() && !unsent(m)
}

/// Pressing `act` again answers its refusals (on the turn `on`, if named): the device lets them go.
fn let_go(m: &Model, act: Doing, on: Option<&str>) -> Vec<Effect> {
    let own: BTreeSet<String> = payload(m)
        .map(|p| refused::declined(&p.waiting, act))
        .unwrap_or_default()
        .into_iter()
        .filter(|(line, _)| on.is_none_or(|turn| turn == *line))
        .map(|(_, own)| own.to_owned())
        .collect();
    if own.is_empty() {
        Vec::new()
    } else {
        vec![acted(own.into_iter().collect())]
    }
}

/// Before Send, where this device's clock is outside the bounds the box takes a line by, what the
/// rule will say of a question sent now, in the rule's words.
fn clock_off(m: &Model) -> Option<Node<Msg>> {
    let skew = m.context.clock.and_then(Skew::of)?;
    writes(m).then(|| {
        para(
            "problem clockoff",
            format!(
                "Check this device's clock before you send: {}.",
                skew.said()
            ),
        )
    })
}

fn acted(lines: Vec<String>) -> Effect {
    Effect::Other(AppEffect::Core {
        ask: Ask::Acted,
        question: runtime::Core::Acted { lines },
    })
}

/// The lines of the turns drawn: what a rewind rests on, so it never sets aside a line the person
/// did not see.
fn drawn_lines(m: &Model) -> Vec<String> {
    payload(m).map(|p| p.lines.clone()).unwrap_or_default()
}

fn regenerate(m: &Model) -> Vec<Effect> {
    again(m)
        .and_then(|q| line_of(m, q.index))
        .map(|question| {
            let mut effects = let_go(m, Doing::Regenerate, None);
            effects.push(Effect::Other(AppEffect::Core {
                ask: Ask::Regenerate,
                question: runtime::Core::Line {
                    line: runtime::Sealing::Again {
                        conversation: m.id.clone(),
                        question,
                        how: runtime::AskedAgain::Regenerate,
                        seen: drawn_lines(m),
                    },
                },
            }));
            effects
        })
        .unwrap_or_default()
}

fn row<'a>(m: &'a Model, key: &card::Key) -> Option<&'a ProposalRow> {
    payload(m)?
        .proposals
        .iter()
        .find(|p| p.index == key.index as usize)
}

fn carded(m: &mut Model, outs: Vec<card::Out>) -> Vec<Effect> {
    let (mut effects, replies) = card::effects(outs, Ask::Card);
    for k in replies {
        let more = m.composer.attach(k.reference());
        effects.extend(composed(m, more));
    }
    effects
}

fn moved(m: &mut Model, to: Option<Scroll>) -> Vec<Effect> {
    to.map(|to| {
        m.pill = false;
        Effect::Scroll { to }
    })
    .into_iter()
    .collect()
}

fn host(m: &mut Model, input: Input) -> Vec<Effect> {
    match input {
        Input::Context(c) => {
            m.context = c;
            Vec::new()
        }
        Input::Held {
            ask: Hold::Window,
            reading,
            ..
        } => windowed(m, reading),
        Input::Held {
            ask: Hold::Block(sha),
            reading,
            ..
        } => {
            m.blocks
                .insert(sha, read::<Rendered>(reading).map(|r| r.html));
            Vec::new()
        }
        Input::Held {
            ask: Hold::Card(held),
            reading,
            ..
        } => {
            m.cards.held(held, reading);
            Vec::new()
        }
        Input::Held {
            ask: Hold::Asks,
            reading,
            ..
        } => hear_asks(m, reading),
        Input::Held {
            ask: Hold::Late,
            reading,
            ..
        } => hear_late(m, reading),
        Input::Held {
            ask: Hold::Titles,
            reading,
            ..
        } => {
            m.known.hear_titles(reading);
            Vec::new()
        }
        Input::Held {
            ask: Hold::Subject(of),
            reading,
            ..
        } => {
            m.known.hear_subject(&of, reading);
            Vec::new()
        }
        Input::Held {
            ask: Hold::Draft,
            reading,
            ..
        } => {
            m.composer.held(reading);
            taken_back(m)
        }
        Input::Held {
            ask: Hold::Uploads,
            reading,
            ..
        } => {
            m.composer.on_device(reading);
            Vec::new()
        }
        Input::Held {
            ask: Hold::Scroll,
            reading,
            ..
        } => {
            scrolled(m, reading);
            Vec::new()
        }
        Input::Held {
            ask: Hold::Shelf,
            reading,
            ..
        } => shelved(m, reading),
        Input::Held {
            ask: Hold::Rested,
            reading,
            ..
        } => m.restore.rested(reading),
        Input::Moved { .. } | Input::Kept { .. } | Input::Changed { .. } => Vec::new(),
        Input::Heard { frame, .. } => heard(m, &frame),
        Input::Opened { .. } => connected(m, Connection::Reaching),
        Input::Lost { .. } => connected(m, Connection::Lost),
        Input::Answered { ask, answer } => asked(m, ask, answer),
    }
}

fn shelved(m: &mut Model, reading: Reading<Answer>) -> Vec<Effect> {
    let restoring = m.restore.shelf(reading);
    landed(m, restoring)
}

/// What the stream said of the box, kept for the words of the lines it does not hold. A fact the
/// box has forgotten since the last reading changes a receipt in the window, so the window is read again.
fn hear_asks(m: &mut Model, reading: Reading<Answer>) -> Vec<Effect> {
    let Reading::Val { v } = read::<Asks>(reading) else {
        return Vec::new();
    };
    if m.asks
        .hear(v)
        .iter()
        .any(|act| matches!(act, Act::Forget { .. }))
    {
        vec![again_window(m)]
    } else {
        Vec::new()
    }
}

fn hear_late(m: &mut Model, reading: Reading<Answer>) -> Vec<Effect> {
    if let Reading::Val { v } = read::<Vec<String>>(reading) {
        m.late = v;
    }
    Vec::new()
}

fn connected(m: &mut Model, now: Connection) -> Vec<Effect> {
    let was = std::mem::replace(&mut m.connection, now);
    let mut effects = match (now, &m.held) {
        (
            Connection::Reaching,
            Held::NotHere(..)
            | Held::Unheard
            | Held::Refused(_)
            | Held::Loaded {
                problem: Some(_), ..
            },
        ) => vec![again_window(m)],
        (
            Connection::Reaching,
            Held::Loading | Held::Failed(_) | Held::Loaded { problem: None, .. },
        )
        | (Connection::Lost, _) => Vec::new(),
    };
    if (was, now) == (Connection::Lost, Connection::Reaching) {
        effects.push(Effect::Other(AppEffect::Sync));
    }
    effects
}

fn heard(m: &mut Model, frame: &str) -> Vec<Effect> {
    match prodrome_json::from_str::<Frame>(frame) {
        Ok(f) => {
            // A written turn comes with the replicas, pulled now.
            let turned = matches!(f, Frame::Turn);
            let landing = std::mem::replace(&mut m.landing, Landing::Done).step(f);
            let mut effects = Vec::new();
            if let Landing::Done = landing {
                m.blocks.clear();
            }
            m.landing = landing;
            if turned {
                effects.push(Effect::Other(AppEffect::Sync));
            }
            effects
        }
        Err(_) => Vec::new(),
    }
}

/// The box moved to a place kept for the route: the reader is above the end, and no new turn moves them.
fn landed(m: &mut Model, restoring: Option<Restoring>) -> Vec<Effect> {
    if restoring.as_ref().is_some_and(Restoring::moves) {
        m.anchor = Anchor::Drifted;
    }
    if let Some(restoring) = &restoring {
        m.folds.open_named(restoring.open()).ok();
        m.cards.open_named(restoring.open());
        open_sought(m);
    }
    let mut effects = restore::effects(restoring);
    effects.extend(folded(m));
    effects
}

/// Opens the lines that hold the cards of the turn a link asked for.
fn open_sought(m: &mut Model) {
    if let (Some(turn), Held::Loaded { grouped, .. }) = (m.sought, &m.held) {
        let p = &grouped.payload;
        m.cards.linked(&p.id, &p.proposals, turn);
    }
}

fn folded(m: &mut Model) -> Vec<Effect> {
    let mut names = m.folds.open_names();
    names.extend(m.cards.open_names());
    m.restore.opened(names)
}

fn follow_folds(m: &mut Model) {
    let Held::Loaded { grouped, .. } = &m.held else {
        return;
    };
    let rounds = grouped.rounds.iter().map(|s| s.key.to_string());
    let turns = grouped.payload.turns.iter().map(|t| t.index);
    m.folds.follow(
        rounds
            .flat_map(|r| [Folded::Earlier(r.clone()), Folded::Trace(r)])
            .chain(turns.flat_map(|t| [Folded::Source(t), Folded::More(t), Folded::Erasing(t)])),
    );
}

fn scrolled(m: &mut Model, reading: Reading<Answer>) {
    if let Reading::Val { v } = read::<runtime::Scrolled>(reading)
        && v.by == runtime::Mover::Reader
    {
        m.anchor = if v.at == runtime::Place::Bottom {
            Anchor::Newest
        } else {
            Anchor::Drifted
        };
        if m.anchor == Anchor::Newest {
            m.pill = false;
        }
    }
}

/// `BlockRender`.
#[derive(Debug, Clone, FromJson)]
struct Rendered {
    html: String,
}

fn windowed(m: &mut Model, reading: Reading<Answer>) -> Vec<Effect> {
    let w = match read::<Windowed>(reading) {
        Reading::Loading => return Vec::new(),
        Reading::Error { e } => {
            match &mut m.held {
                Held::Loaded { problem, .. } => *problem = Some(e),
                Held::Loading
                | Held::Failed(_)
                | Held::NotHere(..)
                | Held::Unheard
                | Held::Refused(_) => {
                    m.held = Held::Failed(e);
                }
            }
            return Vec::new();
        }
        Reading::Val { v } => v,
    };
    let mut effects = Vec::new();
    match w {
        Windowed::NotHere { lines, why } => match &mut m.held {
            Held::Loaded { problem, .. } => *problem = Some(not_here(lines, &why)),
            Held::Loading
            | Held::Failed(_)
            | Held::NotHere(..)
            | Held::Unheard
            | Held::Refused(_) => {
                m.held = Held::NotHere(lines, why);
            }
        },
        Windowed::Unheard => {
            if !matches!(m.held, Held::Loaded { .. }) {
                m.held = Held::Unheard;
            }
        }
        Windowed::Refused { why } => m.held = Held::Refused(why),
        Windowed::Read {
            payload: Worn(payload),
            about,
        } => {
            let state = owed_by_the_box(&payload.payload);
            m.landing = std::mem::replace(&mut m.landing, Landing::Done).settle(state);
            if !matches!(m.landing, Landing::Streaming(..)) {
                m.blocks.clear();
            }
            let n = payload.payload.total;
            let (before, fresh) = (rounds_held(m), m.held_at.is_none());
            let now = payload.rounds.len();
            m.held = Held::Loaded {
                grouped: payload,
                problem: None,
                about,
            };
            if !running(m) || declined(m, Doing::Stop) {
                m.pressed.stopping = Stopping::Free;
            }
            erased_turns(m);
            if fresh {
                open_sought(m);
            }
            m.shown.read(fresh, before, now);
            follow_folds(m);
            effects.extend(seen(m));
            effects.extend(taken_back(m));
            effects.extend(find(m));
            if m.keep {
                m.keep = false;
                effects.push(Effect::Scroll { to: Scroll::Keep });
            } else if m.held_at != Some(n) {
                let fresh = m.held_at.is_none();
                m.held_at = Some(n);
                let to = if fresh {
                    m.anchor = Anchor::Newest;
                    Some(Scroll::End)
                } else {
                    match m.anchor {
                        Anchor::Newest | Anchor::Asking(_) => Some(Scroll::End),
                        Anchor::Drifted => {
                            // The library counts a new row, so it tells of anybody else's question. The answer
                            // to one pressed here has its row from the press, and only the pill tells of it.
                            m.pill |= newest_pressed_here(m);
                            None
                        }
                        Anchor::Question(_) => None,
                    }
                };
                m.placing = to;
            }
        }
    }
    effects.extend(drawn(m));
    effects
}

/// The references the window's turns name in words and in their lists, the landing answer's blocks
/// in words, and what the panel and the composer's chips are about, each once.
fn mentioned(m: &Model) -> Vec<Reference> {
    let turns = payload(m).into_iter().flat_map(|p| &p.turns).flat_map(|t| {
        let listed: &[Reference] = match &t.who {
            Speaker::Person { references, .. }
            | Speaker::Act { references, .. }
            | Speaker::Box { references } => references,
            Speaker::Model { .. } | Speaker::Verb { .. } => &[],
        };
        mentions(&t.text).into_iter().chain(listed.iter().cloned())
    });
    crate::named::once(
        turns
            .chain(
                m.landing
                    .blocks()
                    .iter()
                    .flat_map(|(_, source)| mentions(source)),
            )
            .chain(about(m).cloned())
            .chain(m.composer.mentions()),
    )
}

/// What the page's references read as: its own cards, and what it has heard of the rest.
fn names(m: &Model) -> crate::named::Names<'_> {
    m.known
        .names(payload(m).map(|p| (p.id.as_str(), p.proposals.as_slice())))
}

fn rounds_held(m: &Model) -> usize {
    match &m.held {
        Held::Loaded { grouped, .. } => grouped.rounds.len(),
        Held::Loading | Held::Failed(_) | Held::NotHere(..) | Held::Unheard | Held::Refused(_) => 0,
    }
}

fn round_words(held: &Held, i: usize) -> usize {
    match held {
        Held::Loaded { grouped, .. } => grouped.rounds.get(i).map_or(0, |s| {
            let p = &grouped.payload;
            let turns = s
                .opening
                .iter()
                .chain(&s.trace)
                .chain(&s.answer)
                .chain(&s.earlier);
            turns
                .filter_map(|i| p.turns.iter().find(|t| t.index == *i))
                .map(answer::words)
                .sum()
        }),
        Held::Loading | Held::Failed(_) | Held::NotHere(..) | Held::Unheard | Held::Refused(_) => 0,
    }
}

/// Notes the cards of the rounds on the page, so that one that ends under the person stays as it is.
fn look(m: &mut Model) {
    let Held::Loaded { grouped, .. } = &m.held else {
        return;
    };
    let p = &grouped.payload;
    let shown = &grouped.rounds[grouped.rounds.len().saturating_sub(m.shown.shown())..];
    let on_page: BTreeSet<_> = shown
        .iter()
        .flat_map(|s| s.proposals.iter().copied())
        .collect();
    let rows = p.proposals.iter().filter(|c| on_page.contains(&c.index));
    m.cards.looked_at(&p.id, rows);
}

fn drawn(m: &mut Model) -> Vec<Effect> {
    look(m);
    if !m.shown.whole(rounds_held(m)) {
        return Vec::new();
    }
    let to = m.placing.take();
    let restoring = to.as_ref().and_then(|_| m.restore.drawn());
    let places = restoring.as_ref().is_some_and(Restoring::moves);
    let mut effects = if places { Vec::new() } else { moved(m, to) };
    effects.extend(landed(m, restoring));
    effects.push(Effect::Mark {
        name: "transcript:placed".to_owned(),
    });
    effects
}

/// Finds the questions this page sent in the window it holds.
fn find(m: &mut Model) -> Vec<Effect> {
    let Held::Loaded { grouped, .. } = &m.held else {
        return Vec::new();
    };
    // A first read draws its rounds a slice at a time: a turn in one not drawn yet is not on the page.
    let rounds = &grouped.rounds[..grouped.rounds.len().saturating_sub(m.shown.shown())];
    let undrawn = rounds
        .iter()
        .flat_map(|r| r.opening.iter().chain(&r.earlier).copied())
        .collect();
    let found = m.presses.find(&grouped.payload, &m.retried, &undrawn);
    found
        .into_iter()
        .flat_map(|found| match found {
            Found::Turn(turn) => sent(m, turn),
            Found::Refused(_) => {
                unanswered(m);
                Vec::new()
            }
            Found::Pending | Found::Failed => Vec::new(),
        })
        .collect()
}

/// One question the list was waiting to scroll to will have no turn.
fn unanswered(m: &mut Model) {
    m.anchor = match m.anchor {
        Anchor::Asking(n) if n > 1 => Anchor::Asking(n - 1),
        Anchor::Asking(_) => Anchor::Newest,
        anchor @ (Anchor::Newest | Anchor::Question(_) | Anchor::Drifted) => anchor,
    };
}

fn sent(m: &mut Model, turn: usize) -> Vec<Effect> {
    match m.anchor {
        Anchor::Asking(n) if n > 1 => {
            m.anchor = Anchor::Asking(n - 1);
            Vec::new()
        }
        Anchor::Asking(_) => {
            m.anchor = Anchor::Question(turn);
            let key = round_of(m, turn);
            moved(m, key.map(|field| Scroll::Top { field }))
        }
        Anchor::Newest | Anchor::Question(_) | Anchor::Drifted => Vec::new(),
    }
}

fn round_of(m: &Model, turn: usize) -> Option<String> {
    let Held::Loaded { grouped, .. } = &m.held else {
        return None;
    };
    grouped
        .rounds
        .iter()
        .find(|r| r.opening == Some(turn) || r.trace.contains(&turn))
        .map(|r| format!("round/{}", r.key))
}

fn seen(m: &mut Model) -> Vec<Effect> {
    let Held::Loaded { grouped, .. } = &m.held else {
        return Vec::new();
    };
    let rows = grouped.payload.proposals.clone();
    let outs = m
        .cards
        .settled(|k| rows.iter().find(|r| r.index == k.index as usize));
    card::effects(outs, Ask::Card).0
}

/// The refusal of a line sealed in the tab, in the box's or the tab's words.
fn toast(refused: Option<String>) -> Vec<Effect> {
    refused
        .map(|words| Effect::Toast {
            words,
            kind: ToastKind::Error,
        })
        .into_iter()
        .collect()
}

fn asked(m: &mut Model, ask: Ask, a: Answer) -> Vec<Effect> {
    // A line sealed in the tab is answered with what it sealed, an act with the replica keeping it.
    let sealed = || answered::<runtime::Sealed>(a.clone()).err();
    let refused = match &ask {
        Ask::Stop | Ask::Regenerate | Ask::Erase(_) | Ask::Rename { .. } => sealed(),
        Ask::Said(_) => None,
        Ask::Acted
        | Ask::Forget(_)
        | Ask::Card(_)
        | Ask::Composer(_)
        | Ask::Slice
        | Ask::Tapped => answered::<Kept>(a.clone()).err(),
    };
    match ask {
        Ask::Said(spoken) => answered_said(m, *spoken, answered::<runtime::Sealed>(a.clone())),
        Ask::Stop => {
            if refused.is_some() {
                m.pressed.stopping = Stopping::Free;
            }
            toast(refused)
        }
        Ask::Erase(line) => {
            if refused.is_some() {
                m.pressed.erased.retain(|l| *l != line);
            }
            toast(refused)
        }
        Ask::Regenerate | Ask::Acted => toast(refused),
        Ask::Rename { title } => {
            if let Some(words) = refused {
                vec![Effect::Toast {
                    words,
                    kind: ToastKind::Error,
                }]
            } else {
                if m.renaming.as_ref() == Some(&title) {
                    m.renaming = None;
                }
                Vec::new()
            }
        }
        Ask::Forget(fact) => refused
            .map(|e| Effect::Toast {
                words: format!("Could not forget fact {fact}: {e}"),
                kind: ToastKind::Error,
            })
            .into_iter()
            .collect(),
        Ask::Card(asking) => {
            let rows = payload(m).map(|p| p.proposals.clone()).unwrap_or_default();
            let outs = m.cards.asked(asking, a, |k| {
                rows.iter().find(|p| p.index == k.index as usize)
            });
            carded(m, outs)
        }
        Ask::Composer(c) => {
            let outs = m.composer.answered(&c, a);
            composed(m, outs)
        }
        Ask::Tapped => {
            m.tapped = answered::<u64>(a).unwrap_or(m.tapped);
            Vec::new()
        }
        Ask::Slice => {
            m.shown.more(rounds_held(m), |i| round_words(&m.held, i));
            let mut effects = find(m);
            effects.extend(drawn(m));
            effects
        }
    }
}

const AWAY: &str = "This conversation is not on this device. It comes when the box is back.";

fn not_here(lines: u32, why: &str) -> String {
    format!(
        "Not on this device yet: {lines} {} of this conversation ({why}).",
        suzatary_base::spelling::plural(lines, "line", "lines")
    )
}

fn title(m: &Model) -> String {
    match &m.held {
        Held::Loaded { grouped, .. } => chats::named(&grouped.payload.title).to_owned(),
        Held::Failed(_) => "Conversation".to_owned(),
        Held::Loading | Held::NotHere(..) | Held::Unheard | Held::Refused(_) => String::new(),
    }
}

/// A conversation's name, of at most 80 characters.
const NAME: components::Keyed = components::Keyed::Line {
    most: std::num::NonZeroU16::new(80),
};

fn act(class: &str, label: &str, msg: Msg) -> Node<Msg> {
    view! { Button {Type => "button", Class => class} @click(msg) [label] }
}

/// The box is out of reach and the device has shown none of the conversation. `Loading` counts: a device that never
/// ended a whole pull answers nothing until it does.
fn away(m: &Model) -> bool {
    matches!(m.held, Held::Loading | Held::Unheard)
        && m.connection == Connection::Lost
        && !unfound(m)
}

fn head(m: &Model) -> Node<Msg> {
    let model = payload(m)
        .map(|p| p.model.clone())
        .filter(|named| !named.is_empty());
    let waiting = matches!(m.held, Held::Loading) && !away(m);
    let heading = match &m.renaming {
        Some(typed) => {
            let named = typed.clone();
            view! { Div "renameline" [components::field(
                &components::Field::new("rename", "Conversation name", NAME, typed),
                move |heard| match heard {
                    components::Heard::Typed(components::Typed(words)) => Msg::Renamed(words),
                    components::Heard::Enter => Msg::Named(Some(named.clone())),
                    components::Heard::Escape => Msg::Named(None),
                },
            ), act("act act-cancelrename", "Cancel", Msg::Named(None))] }
        }
        None => {
            view! { H1 {Class => if waiting { "pagetitle pagewaiting" } else { "pagetitle" }, Title => model} [title(m)] }
        }
    };
    let rename =
        (writes(m) && m.renaming.is_none()).then(|| act("act act-rename", "Rename", Msg::Rename));
    view! { Div "convhead" [heading, view! { Span "convwrites" [rename] }] }
}

fn panel_header(m: &Model, about: Option<&Reference>) -> Node<Msg> {
    let title = about.map(|r| crate::named::words(r, names(m)));
    let (said, whole) = match (&m.held, title) {
        (Held::Loaded { .. }, None) => (String::new(), "Whole conversation →"),
        (Held::Loaded { about: said, .. }, Some(title)) => match said {
            About::Asked => (format!("About {title} · "), "Whole conversation →"),
            About::Quiet => (
                format!("Nothing about {title} yet · "),
                "whole conversation →",
            ),
            About::Unheard => (
                format!("Talk about {title} may not be on this device yet · "),
                "whole conversation →",
            ),
        },
        (
            Held::Loading | Held::Failed(_) | Held::NotHere(..) | Held::Unheard | Held::Refused(_),
            _,
        ) => return view! { Div "frameheader" [] },
    };
    view! { Div "frameheader" [
        view! { Span [said] },
        link("", Place::conversation(&m.id), whole),
    ] }
}

fn reader(m: &Model, by: &str) -> bool {
    m.context.actor.as_deref() == Some(by)
}

/// The words of a turn as the reader reads them: their own act begins "You" where the stored words
/// begin with their name.
fn words<'a>(m: &Model, t: &'a TurnRow) -> std::borrow::Cow<'a, str> {
    match &t.who {
        Speaker::Act { by, .. } if reader(m, by) => {
            match t
                .text
                .strip_prefix(&suzatary_base::spelling::capitalised(by))
            {
                Some(rest) => format!("You{rest}").into(),
                None => t.text.as_str().into(),
            }
        }
        Speaker::Person { .. }
        | Speaker::Model { .. }
        | Speaker::Verb { .. }
        | Speaker::Act { .. }
        | Speaker::Box { .. } => t.text.as_str().into(),
    }
}

fn speaker(m: &Model, t: &TurnRow) -> String {
    match &t.who {
        Speaker::Person { .. } => "You".to_owned(),
        Speaker::Model { .. } => SECRETARY.to_owned(),
        Speaker::Act { by, .. } if reader(m, by) => "You".to_owned(),
        Speaker::Act { by, .. } => suzatary_base::spelling::capitalised(by),
        Speaker::Box { .. } => "The box".to_owned(),
        Speaker::Verb {
            verb,
            outcome: VerbOutcome::Refused,
        } => format!("{verb} — refused"),
        Speaker::Verb { verb, .. } => verb.clone(),
    }
}

fn gone_why(g: &TurnGone) -> &'static str {
    match g {
        TurnGone::Asked { .. } => "asked",
        TurnGone::Forgot { .. } => "forgot",
        TurnGone::Missing => "missing",
        TurnGone::Withheld => "withheld",
    }
}

fn refused(t: &TurnRow) -> bool {
    matches!(
        t.who,
        Speaker::Verb {
            outcome: VerbOutcome::Refused,
            ..
        }
    )
}

fn queued(t: &TurnRow) -> bool {
    matches!(t.who, Speaker::Person { queued: true, .. })
}

/// A model turn with no words draws nothing; one whose words are gone draws why.
fn silent(t: &TurnRow) -> bool {
    matches!(t.who, Speaker::Model { .. }) && t.text.is_empty() && t.gone.is_none()
}

fn line_of(m: &Model, index: usize) -> Option<String> {
    let payload = payload(m)?;
    let at = payload.turns.iter().position(|t| t.index == index)?;
    payload.lines.get(at).cloned()
}

fn declined(m: &Model, act: Doing) -> bool {
    payload(m).is_some_and(|p| !refused::declined(&p.waiting, act).is_empty())
}

/// An erasure whose turn reads erased, or that the box refused, is no longer owed a word.
fn erased_turns(m: &mut Model) {
    let Some(p) = payload(m) else { return };
    let refused: Vec<&str> = refused::declined(&p.waiting, Doing::Erase)
        .into_iter()
        .map(|(line, _)| line)
        .collect();
    let owed: Vec<String> = m
        .pressed
        .erased
        .iter()
        .filter(|line| {
            !refused.contains(&line.as_str())
                && p.lines
                    .iter()
                    .zip(&p.turns)
                    .any(|(l, t)| l == *line && t.gone.is_none())
        })
        .cloned()
        .collect();
    m.pressed.erased = owed;
}

/// The box's last ruling on the turn `t`'s line, where this device wrote it and the box does not
/// hold it.
fn ruling<'m>(m: &'m Model, t: &TurnRow) -> Option<&'m Ruling> {
    let line = line_of(m, t.index)?;
    payload(m)?
        .waiting
        .iter()
        .find(|w| w.line == line)
        .map(|w| &w.ruling)
}

/// Whether the box can be reached for `t`'s line: not, once the stream gave up or the shell has
/// said the line is still on its way, which is also when its toast speaks.
fn reach(m: &Model, t: &TurnRow) -> Connection {
    match line_of(m, t.index) {
        Some(line) if m.late.contains(&line) => Connection::Lost,
        Some(_) | None => m.connection,
    }
}

/// What a turn of this device's says of its line, from the box's ruling and reach.
pub(crate) fn own_words(ruling: &Ruling, connection: Connection) -> Option<String> {
    match (ruling, connection) {
        (Ruling::Unsent, Connection::Reaching) => Some("Sending…".to_owned()),
        (Ruling::Unsent, Connection::Lost) => Some(format!(
            "Not sent: the box cannot be reached. {}",
            crate::outbox::GOES_WHEN_BACK
        )),
        (Ruling::Trust, _) => Some(
            "Not sent: this device waits to be trusted. Tap its card on a trusted device."
                .to_owned(),
        ),
        (Ruling::Later { why }, _) => Some(format!("Not taken yet: {why}")),
        (Ruling::Refused { .. } | Ruling::Declined { .. }, _) => None,
    }
}

/// What a turn of this device's says of its erasure the box does not hold: the words are gone from
/// this device, and the box's copy stays until it hears.
fn erase_words(ruling: &Ruling, connection: Connection) -> Option<String> {
    match (ruling, connection) {
        (Ruling::Unsent, Connection::Reaching)
        | (Ruling::Refused { .. } | Ruling::Declined { .. }, _) => None,
        (Ruling::Unsent, Connection::Lost) => Some(format!(
            "Not erased at the box yet: it cannot be reached. {}",
            crate::outbox::GOES_WHEN_BACK
        )),
        (Ruling::Trust, _) => Some(
            "Not erased at the box yet: this device waits to be trusted. Tap its card on a trusted device."
                .to_owned(),
        ),
        (Ruling::Later { why }, _) => Some(format!("Not taken yet: {why}")),
    }
}

/// Whether a line of this device's that the box has not taken is on its way, so the answer's
/// controls wait for it.
fn unsent(m: &Model) -> bool {
    payload(m).is_some_and(|p| p.waiting.iter().any(|w| !w.ruling.is_final()))
}

/// The conversation's state as the box holds it: a person's turn owed that the box does not hold
/// yet (this device's, unsent or waiting) is no turn the box is answering, so the conversation
/// reads idle while every person's turn queued is such a turn. Queued with no person's turn
/// queued (an act the box owes a round) is the box's, and stays queued.
fn owed_by_the_box(p: &ConversationPayload) -> ConversationState {
    let own = |t: &&TurnRow| {
        p.turns
            .iter()
            .position(|row| row.index == t.index)
            .and_then(|at| p.lines.get(at))
            .is_some_and(|line| p.waiting.iter().any(|w| w.line == *line))
    };
    let queued: Vec<&TurnRow> = p.turns.iter().filter(|t| queued(t)).collect();
    match p.state {
        ConversationState::Queued if !queued.is_empty() && queued.iter().all(own) => {
            ConversationState::Idle
        }
        state => state,
    }
}

/// The first refused question placed into the composer where it takes words back (its draft read,
/// nothing typed or attached since), and acted on: the draft is the device's, so every tab reads
/// the same words. A title stays on the refusal. Where the person has typed since, the question
/// stays there too.
fn taken_back(m: &mut Model) -> Vec<Effect> {
    let Some((line, sent)) = payload(m).and_then(|p| refused::question(&p.waiting, &m.retried))
    else {
        return Vec::new();
    };
    let Some(outs) = m.composer.place(&sent) else {
        return Vec::new();
    };
    let mut effects = composed(m, outs);
    effects.push(acted(vec![line]));
    effects
}

/// Each question the box refused, as the message it was, and why.
fn refusals(m: &Model) -> impl Iterator<Item = (Draft, String)> + '_ {
    let waiting = payload(m).map_or(&[][..], |p| p.waiting.as_slice());
    waiting.iter().filter_map(|w| {
        let (line, why, sent) =
            refused::asked(w).filter(|(line, ..)| !m.retried.contains(*line))?;
        let turn = view! { Div "turnheld ownrefusal" {Data("who") => "person"} [
            view! { P "ownwords" [sent.text.as_str()] },
            view! { Div "turncontrols" [
                button("Copy", Go::Act(Msg::Copy(sent.text.clone()))),
                button("Dismiss", Go::Act(Msg::Dismissed(line.to_owned()))),
            ] },
        ] };
        let draft = Draft {
            key: said::Key::Asked(m.presses.of_refused(line)),
            by: said::reached(None),
            at: None,
            field: None,
            parts: vec![("opening".to_owned(), turn)],
            growing: false,
        };
        Some((draft, format!("The box refused what you wrote: {why}")))
    })
}

/// What else the box refused: a title, or an act on a turn.
fn other_refusals(m: &Model) -> Node<Msg> {
    let waiting: Vec<Waiting> = payload(m).map_or_else(Vec::new, |p| {
        p.waiting
            .iter()
            .filter(|w| refused::asked(w).is_none())
            .cloned()
            .collect()
    });
    refused::view(&waiting, Msg::Copy, Msg::Dismissed)
}

/// A refused question, sent again in its words. It leaves the page at once, stands again if the send fails, and its
/// line is let go once the tab has sealed the new one.
fn resend(m: &mut Model, question: &Question) -> Vec<Effect> {
    let Some(line) = m.presses.refused_line(question) else {
        return Vec::new();
    };
    let sent = payload(m)
        .into_iter()
        .flat_map(|p| p.waiting.iter())
        .filter_map(refused::asked)
        .find(|(of, ..)| *of == line)
        .map(|(_, _, sent)| sent);
    sent.map_or_else(Vec::new, |sent| {
        m.retried.insert(line.clone());
        say(m, &sent, Some(line))
    })
}

fn erase(m: &Model, t: &TurnRow) -> Node<Msg> {
    let parts = if m.erasing == Some(t.index) {
        let key = Folded::Erasing(t.index);
        let open = m.folds.of(&key, Fold::Shut);
        vec![
            view! { Span "eraseask" [ErasureList::QUESTION] },
            view! { Span "proposalconfirm" [ErasureList::of_all_holders().short()] },
            view! { Button "act act-erase confirming" {Type => "button"} @click(Msg::Erase(t.index)) ["Erase"] },
            view! { Button "act act-keep" {Type => "button"} @click(Msg::Erasing(None)) ["Keep"] },
            erasure::fold(open, format!("erase-{}", t.index), Msg::Flip(key)),
        ]
    } else {
        vec![
            view! { Button "act act-erase" {Type => "button"} @click(Msg::Erasing(Some(t.index))) ["Erase"] },
        ]
    };
    view! { Div "turnerase" [parts] }
}

/// The words of a turn, or what stands for them: "Erasing…" while its erasure is pressed or held.
fn turn_body(
    m: &Model,
    names: Names<'_>,
    t: &TurnRow,
    rich: Option<&Vec<suzatary_topics::wire::topics::BlockRow>>,
    erasing: bool,
) -> Node<Msg> {
    if erasing {
        return view! { Div "turntext turnerasing" ["Erasing…"] };
    }
    match (&t.gone, rich) {
        (Some(g), _) => {
            view! { Div "turntext turngone" {Data("gone") => gone_why(g)} [t.text.as_str()] }
        }
        (None, Some(blocks)) => {
            answer::blocks(blocks, names, Chips::Conversation(&m.id), Msg::Copy)
        }
        (None, None) => prose(
            crate::part::Tag::Div,
            "turntext",
            &words(m, t),
            Some((crate::part::Who::of(&t.who), names)),
            Chips::Conversation(&m.id),
        ),
    }
}

/// What a turn holds, below who said it and when; `speaker` names one inside an answer's fold, and
/// `waits` is what the box has not yet done with its words.
fn turn(
    m: &Model,
    names: Names<'_>,
    t: &TurnRow,
    reply: bool,
    tucked: Option<Node<Msg>>,
    speaker: Option<String>,
    waits: Option<String>,
) -> Node<Msg> {
    let erasing = erasing(m, t);
    let class = format!(
        "turnheld{}{}",
        if refused(t) { " refused" } else { "" },
        if t.gone.is_some() && !erasing {
            " gone"
        } else {
            ""
        }
    );
    let rich = match (&t.who, &t.gone) {
        (Speaker::Model { blocks }, None) if !blocks.is_empty() && !erasing => Some(blocks),
        (
            Speaker::Model { .. }
            | Speaker::Person { .. }
            | Speaker::Verb { .. }
            | Speaker::Act { .. }
            | Speaker::Box { .. },
            _,
        ) => None,
    };
    let body = turn_body(m, names, t, rich, erasing);
    let (files, references): (
        &[suzatary_topics::wire::topics::AttachmentRow],
        &[Reference],
    ) = match &t.who {
        Speaker::Person {
            references,
            attachments,
            ..
        } => (attachments, references),
        Speaker::Act { references, .. } | Speaker::Box { references } => (&[], references),
        Speaker::Model { .. } | Speaker::Verb { .. } => (&[], &[]),
    };
    let photos = (!files.is_empty()).then(|| {
        view! { Div "turnphotos" [files.iter().map(|f| {
            let a = composer::attachment(f);
            if f.private.is_empty() && f.media_type != "application/pdf" {
                view! { A {Href => Place::Attachment(&f.id).href()} [a] }
            } else {
                a
            }
        }).collect::<Vec<_>>()] }
    });
    let refs = (!references.is_empty()).then(|| {
        view! { Div "turnrefs" [references.iter().map(|r| crate::named::mention(r, names)).collect::<Vec<_>>()] }
    });
    let replies = reply
        && !erasing
        && t.gone.is_none()
        && matches!(t.who, Speaker::Model { .. } | Speaker::Person { .. });
    let reply = replies.then(|| reply_to(&t.text));
    let erasable = writes(m) && t.gone.is_none() && !erasing;
    let at_rest = !erasable || m.erasing != Some(t.index);
    let folding = |fold: Folded, prefix: &str| answer::Folding {
        id: format!("{prefix}-{}", t.index),
        fold: m.folds.of(&fold, Fold::Shut),
        flip: Msg::Flip(fold),
    };
    let mut items = rich
        .map(|b| {
            answer::copies(
                &t.text,
                b,
                Msg::Copy,
                folding(Folded::Source(t.index), "turnsource"),
            )
        })
        .unwrap_or_default();
    if erasable {
        // A queued question keeps its menu: a message above the answer that drew otherwise once the
        // answer is done would hold the finished answer behind the updates line.
        items.push(if queued(t) {
            view! { Span "erasewaits" ["It can be erased once it is answered."] }
        } else {
            erase(m, t)
        });
    }
    items.extend(tucked);
    let menu = answer::more(items, folding(Folded::More(t.index), "turnmenu"), !at_rest);
    let controls =
        (reply.is_some() || menu.is_some()).then(|| view! { Div "turncontrols" [reply, menu] });
    view! { Div {Class => class, Data("who") => Who::of(&t.who).name()} [
        speaker.map(|name| view! { Div "stepname" [name] }),
        body,
        photos,
        refs,
        waits.map(|words| para("turnnote", words)),
        controls,
    ] }
}

fn reply_to(text: &str) -> Node<Msg> {
    view! { Button "turnreply" {Type => "button"} @click(Msg::Quote(text.to_owned())) ["Reply"] }
}

/// Pressed and not read erased yet, or read erased on this device while the box has not heard.
fn erasing(m: &Model, t: &TurnRow) -> bool {
    match t.gone {
        None => line_of(m, t.index).is_some_and(|l| m.pressed.erased.contains(&l)),
        Some(_) => ruling(m, t).is_some_and(|ruling| !ruling.is_final()),
    }
}

/// What this device says of a turn's line the box does not hold: of its words, or of their erasure.
fn waits(m: &Model, t: &TurnRow) -> Option<String> {
    let ruling = ruling(m, t)?;
    let connection = reach(m, t);
    if t.gone.is_some() {
        erase_words(ruling, connection)
    } else {
        own_words(ruling, connection)
    }
}

fn family(verb: &str) -> &str {
    match verb {
        "search" | "show" | "thread" | "mail_pdf" => "mail",
        "todo_show" | "list_open_todos" | "todo_add" | "todo_update" => "todos",
        "context" | "briefing" | "briefing_delta" => "notes",
        v if v.starts_with("propose_") => "proposals",
        v => v,
    }
}

fn elapsed(ms: i64) -> String {
    let seconds = ms / 1000;
    match (seconds / 60, seconds % 60) {
        (0, s) => format!("{s} s"),
        (min, 0) => format!("{min} min"),
        (min, s) => format!("{min} min {s} s"),
    }
}

/// `None` when nothing was checked.
fn fold_line(
    trace: &[&TurnRow],
    opening: Option<&TurnRow>,
    answer: Option<&TurnRow>,
) -> Option<(String, bool)> {
    let mut counts: Vec<(String, u32)> = Vec::new();
    let mut refused_any = false;
    for t in trace {
        if let Speaker::Verb { verb, outcome } = &t.who {
            refused_any |= *outcome == VerbOutcome::Refused;
            let f = family(verb).to_owned();
            match counts.iter_mut().find(|(g, _)| *g == f) {
                Some((_, n)) => *n += 1,
                None => counts.push((f, 1)),
            }
        }
    }
    if counts.is_empty() {
        return None;
    }
    let parts: Vec<String> = counts.iter().map(|(f, n)| format!("{f} ({n})")).collect();
    let mut label = format!("Checked {}", parts.join(", "));
    let opened = opening
        .or(trace.first().copied())
        .map_or("", |t| t.at.as_str());
    let closed = answer.map_or("", |t| t.at.as_str());
    if let (Some(a), Some(b)) = (zone::ms(opened), zone::ms(closed))
        && b >= a
    {
        label = format!("{label} · {}", elapsed(b - a));
    }
    Some((label, refused_any))
}

fn receipt(m: &Model, r: &Receipt) -> Node<Msg> {
    let (fact, state) = match r {
        Receipt::Standing { fact, .. } => (fact.0, "standing"),
        Receipt::Forgotten { fact } => (fact.0, "forgotten"),
        Receipt::Merged { fact, .. } => (fact.0, "merged"),
        Receipt::Unread { fact } => (fact.0, "unread"),
    };
    let words = match r {
        Receipt::Standing { text, .. } => view! { Span "receipttext" [text.as_str()] },
        Receipt::Forgotten { .. } | Receipt::Merged { .. } | Receipt::Unread { .. } => {
            view! { Span "receiptfact" [format!("fact {fact}")] }
        }
    };
    let tail = match r {
        Receipt::Forgotten { .. } => Some(vec![
            mark(Mark::Diamond),
            view! { Span "receiptstate" ["forgotten"] },
        ]),
        Receipt::Merged { into, .. } => Some(vec![
            mark(Mark::Diamond),
            view! { Span "receiptstate" [format!("merged into fact {}", into.0)] },
        ]),
        Receipt::Standing { .. } | Receipt::Unread { .. } if writes(m) => {
            let idle = || view! { Button "act forget" {Type => "button"} @click(Msg::Forget(fact)) ["Forget"] };
            let asked = Act::Forget {
                fact: suzatary_memory::secretary::memory::FactId(fact),
            };
            m.asks
                .control(&asked, "memorydoing", "Forgetting…", idle)
                .map(|control| vec![mark(Mark::Diamond), control])
        }
        Receipt::Standing { .. } | Receipt::Unread { .. } => None,
    };
    view! { P "receipt" {Data("fact") => fact.to_string(), Data("state") => state} [link("", Place::Memory, "Remembered"), ": ", words, tail] }
}

fn drawn_card<'a>(m: &'a Model, p: &'a ConversationPayload, row: &'a ProposalRow) -> Drawn<'a> {
    Drawn {
        conversation: &p.id,
        row,
        placed: Placed::Conversation,
        reach: &m.context.reach,
        offsets: &m.context.offsets,
        names: names(m),
        opened: false,
    }
}

fn card(m: &Model, p: &ConversationPayload, row: &ProposalRow) -> Node<Msg> {
    m.cards.view(drawn_card(m, p, row), Vec::new(), Msg::Card)
}

/// A message while its parts are gathered. Each part keeps its own key, so an answer's HTML
/// arriving keeps the cards beneath it.
struct Draft {
    key: said::Key,
    by: By,
    at: Option<i64>,
    /// The round it answers or asks, where an edit or a send places the page.
    field: Option<String>,
    parts: Vec<(String, Node<Msg>)>,
    growing: bool,
}

impl Draft {
    fn item(mut self, before: &mut i64) -> said::Item {
        *before = self.at.unwrap_or(*before);
        // A card, or a change to one, is read from another store than the answer's words, so it can come to an answer at
        // any time. The last message of a talk takes that at once only while it says it grows; said of an empty hidden
        // part, it draws and announces nothing.
        if matches!(self.key, said::Key::Answered(_)) && !self.growing {
            let more = view! { Span "answermore" {Hidden => true, Unfinished => "true"} };
            self.parts.push(("more".to_owned(), more));
        }
        // What an edit or a send places the page by, at the message's own top: the time over the words
        // and the bubble's room are part of what is placed.
        if let Some(field) = self.field {
            let top = view! { Span "turnfield" {Data("field") => field} };
            self.parts.insert(0, ("field".to_owned(), top));
        }
        let held = el(Tag::Div)
            .set(Class, "turnparts")
            .named(self.parts)
            .node();
        said::Item {
            key: self.key,
            message: Message {
                by: self.by,
                at: Moment(*before),
                said: if self.growing {
                    Bubble::Growing(held)
                } else {
                    Bubble::Drawn(held)
                },
            },
            refused: None,
        }
    }
}

/// The question of a round, as the message of whoever opened it.
fn question_message(m: &Model, names: Names<'_>, name: Question, t: &TurnRow) -> Draft {
    let key = t.index;
    let waits = waits(m, t);
    let mine = match &t.who {
        Speaker::Person { .. } => true,
        Speaker::Act { by, .. } => reader(m, by),
        Speaker::Model { .. } | Speaker::Verb { .. } | Speaker::Box { .. } => false,
    };
    // How far a message got is said of the reader's own words, by the talk.
    let (by, waits) = match (mine, t.gone.is_none()) {
        (true, true) => (said::reached(waits), None),
        (true, false) => (said::reached(None), waits),
        (false, _) => (By::Other(speaker(m, t)), waits),
    };
    let turn = turn(m, names, t, writes(m), None, None, waits);
    Draft {
        key: said::Key::Asked(name),
        by,
        at: zone::ms(&t.at),
        field: Some(format!("round/{key}")),
        parts: vec![("opening".to_owned(), turn)],
        growing: false,
    }
}

/// A card as the talk shows it: whole, or on its line once it is over.
fn talked(m: &Model, p: &ConversationPayload, row: &ProposalRow) -> Node<Msg> {
    match m.cards.lies(&p.id, row) {
        Lies::Whole => card(m, p, row),
        Lies::Over | Lies::TakenBack => m.cards.line(drawn_card(m, p, row), Msg::Card),
    }
}

/// The cards of a message, those taken back beside each other on one line.
fn stacked(m: &Model, p: &ConversationPayload, cards: &[&ProposalRow]) -> Vec<(String, Node<Msg>)> {
    let one = |row: &&ProposalRow| (format!("p{}", row.index), talked(m, p, row));
    over::runs(cards, |row| m.cards.lies(&p.id, row) == Lies::TakenBack)
        .flat_map(|held| {
            let lines: Vec<_> = held.iter().map(one).collect();
            if lines.len() == 1 {
                return lines;
            }
            let run = m
                .cards
                .run(&p.id, held, &m.context.offsets, lines, Msg::Card);
            run.into_iter().collect()
        })
        .collect()
}

/// The cards a round draws under its answer.
fn cards_of<'a>(m: &Model, p: &'a ConversationPayload, s: &Round) -> Vec<&'a ProposalRow> {
    let above = subject(m, p).map(|row| row.index);
    (s.proposals.iter())
        .filter(|i| Some(**i) != above)
        .filter_map(|i| p.proposals.iter().find(|c| c.index == *i))
        .collect()
}

/// Whether a turn only says what `cards` say themselves: the box's words beside the cards it took back.
fn announces(m: &Model, p: &ConversationPayload, t: &TurnRow, cards: &[&ProposalRow]) -> bool {
    matches!(t.who, Speaker::Box { .. })
        && cards.iter().any(|row| row.why == t.text)
        && cards
            .iter()
            .all(|row| m.cards.lies(&p.id, row) == Lies::TakenBack)
}

/// What a round's question was answered with: its earlier attempt, what was checked, what was
/// remembered and the answer. Its cards come after.
fn answer_message(m: &Model, p: &ConversationPayload, s: &Round, name: Question) -> Draft {
    let names = names(m);
    let at = |i: usize| p.turns.iter().find(|t| t.index == i);
    let reply = writes(m);
    let opening = s.opening.and_then(at);
    let trace: Vec<&TurnRow> = s.trace.iter().filter_map(|i| at(*i)).collect();
    let answer = s.answer.and_then(at);
    let earlier: Vec<&TurnRow> = s.earlier.iter().filter_map(|i| at(*i)).collect();
    let step =
        |t: &TurnRow, reply: bool| turn(m, names, t, reply, None, Some(speaker(m, t)), waits(m, t));
    let mut parts: Vec<(String, Node<Msg>)> = Vec::new();
    if !earlier.is_empty() {
        let key = Folded::Earlier(s.key.to_string());
        let open = m.folds.of(&key, Fold::Shut);
        parts.push(("earlier".to_owned(), view! { Div "roundfold earlierattempt" [
            Disclosure::new("Earlier attempt", open, format!("earlier-{}", s.key)).drawn("", Msg::Flip(key), || vec![
                view! { Div "roundfoldbody" [earlier.iter().filter(|t| !silent(t)).map(|t| step(t, false)).collect::<Vec<_>>()] },
            ]),
        ] }));
    }
    let checked = fold_line(&trace, opening, answer);
    let refused_any = checked.as_ref().is_some_and(|(_, r)| *r);
    let calls = checked.map(|(words, refused_any)| {
        let key = Folded::Trace(s.key.to_string());
        let label = if refused_any {
            Label::counted(words, Count { shown: "refused".to_owned(), said: "a call was refused".to_owned() })
        } else {
            Label::from(words)
        };
        view! { Div "roundfold" [
            Disclosure::new(label, m.folds.of(&key, Fold::Shut), format!("trace-{}", s.key)).drawn("", Msg::Flip(key), || vec![
                view! { Div "roundfoldbody" [trace.iter().filter(|t| !silent(t)).map(|t| step(t, reply)).collect::<Vec<_>>()] },
            ]),
        ] }
    });
    let tuck = calls.is_some() && !refused_any && answer.is_some();
    let (trace_part, tucked) = if tuck { (None, calls) } else { (calls, None) };
    if let Some(c) = trace_part {
        parts.push(("trace".to_owned(), c));
    }
    for t in &trace {
        if let Speaker::Verb {
            outcome: VerbOutcome::Remembered { receipt: r },
            ..
        } = &t.who
        {
            parts.push((format!("m{}", t.index), receipt(m, r)));
        }
    }
    if let Some(a) = answer.filter(|t| !silent(t)) {
        parts.push((
            "answer".to_owned(),
            turn(m, names, a, reply, tucked, None, waits(m, a)),
        ));
    }
    let when = answer.or(trace.first().copied()).or(opening);
    Draft {
        key: said::Key::Answered(name),
        by: By::Other(SECRETARY.to_owned()),
        at: when.and_then(|t| zone::ms(&t.at)),
        field: opening.is_none().then(|| format!("round/{}", s.key)),
        parts,
        growing: false,
    }
}

/// The rounds still owed an answer, by their keys: the last, while one is coming, and the questions of a person
/// right before it that no answer has come to either.
fn owed_rounds(m: &Model) -> Vec<usize> {
    let Held::Loaded { grouped, .. } = &m.held else {
        return Vec::new();
    };
    let p = &grouped.payload;
    let mut owed: Vec<usize> = grouped
        .rounds
        .iter()
        .rev()
        .enumerate()
        .map_while(|(back, s)| {
            let opening = p.turns.iter().find(|t| Some(t.index) == s.opening)?;
            let asks = back == 0 || matches!(opening.who, Speaker::Person { .. });
            let coming = owed_by_the_box(p) != ConversationState::Idle
                || ruling(m, opening).is_some_and(|ruling| !ruling.is_final());
            (asks && s.answer.is_none() && coming).then_some(s.key)
        })
        .collect();
    owed.reverse();
    owed
}

/// Whether the newest round in the window is one this page asked.
fn newest_pressed_here(m: &Model) -> bool {
    let Held::Loaded { grouped, .. } = &m.held else {
        return false;
    };
    let newest = grouped.rounds.last().map(|s| Found::Turn(s.key));
    newest.is_some_and(|turn| m.presses.iter().any(|press| press.found == turn))
}

/// Whether a press is one no window holds.
fn unfound(m: &Model) -> bool {
    m.presses.iter().any(|press| press.found == Found::Pending)
}

/// The questions an answer is still to come to.
fn owed(m: &Model) -> Vec<Question> {
    let pending = m.presses.iter().filter(|p| p.found == Found::Pending);
    owed_rounds(m)
        .into_iter()
        .map(|turn| m.presses.of_turn(turn))
        .chain(pending.map(|p| p.name.clone()))
        .collect()
}

/// The questions that say why the box does not hold them.
fn kept(m: &Model) -> BTreeSet<Question> {
    let turns = payload(m).into_iter().flat_map(|p| &p.turns);
    turns
        .filter(|t| match ruling(m, t) {
            Some(Ruling::Unsent) => reach(m, t) == Connection::Lost,
            Some(Ruling::Trust | Ruling::Later { .. }) => true,
            Some(Ruling::Refused { .. } | Ruling::Declined { .. }) | None => false,
        })
        .map(|t| m.presses.of_turn(t.index))
        .collect()
}

/// The questions whose answer's row is gone: refused, unsealed or stopped, and those a later question's one answer
/// covers.
fn ended(m: &Model) -> Vec<Question> {
    let owed_turns = owed_rounds(m);
    let mut covered = owed(m);
    covered.pop();
    let unanswered = |turn: usize| {
        matches!(&m.held, Held::Loaded { grouped, .. }
            if grouped.rounds.iter().any(|s| s.key == turn && s.answer.is_none()))
    };
    let pressed = m.presses.iter().filter(|p| match p.found {
        Found::Refused(_) | Found::Failed => true,
        Found::Turn(turn) => unanswered(turn) && !owed_turns.contains(&turn),
        Found::Pending => false,
    });
    covered.extend(pressed.map(|p| p.name.clone()));
    covered
}

/// The answer the box owes, to every question still waiting: one row under the last of them, there from the press.
fn awaited(name: Question) -> Draft {
    Draft {
        key: said::Key::Answered(name),
        by: By::Other(SECRETARY.to_owned()),
        at: None,
        field: None,
        parts: Vec::new(),
        growing: true,
    }
}

/// The talk the page holds: its rounds, what the box refused, then the questions no window holds and the answer
/// owed, which grows in the last row.
fn messages(m: &Model) -> Vec<said::Item> {
    let names = names(m);
    let coming = owed_rounds(m);
    let last = owed(m).pop();
    let mut said = Vec::new();
    let mut asked = Vec::new();
    let mut answer = None;
    if let Held::Loaded { grouped, .. } = &m.held {
        let p = &grouped.payload;
        let shown = &grouped.rounds[grouped.rounds.len().saturating_sub(m.shown.shown())..];
        let rounds = shown.iter().map(|s| {
            let name = m.presses.of_turn(s.key);
            let cards = cards_of(m, p, s);
            let owed = coming.contains(&s.key);
            let held = answer_message(m, p, s, name.clone());
            let opening = s
                .opening
                .and_then(|i| p.turns.iter().find(|t| t.index == i))
                .filter(|t| !silent(t) && (owed || !announces(m, p, t, &cards)))
                .map(|t| question_message(m, names, name.clone(), t));
            over::Round {
                says: owed || opening.is_some() || !held.parts.is_empty(),
                message: (opening, held, name, owed),
                cards,
            }
        });
        for round in over::joined(rounds) {
            let (opening, mut held, name, owed) = round.message;
            held.parts.extend(stacked(m, p, &round.cards));
            let into = if owed { &mut asked } else { &mut said };
            into.extend(opening);
            if owed && last.as_ref() == Some(&name) {
                answer = Some(Draft {
                    growing: true,
                    ..held
                });
            } else {
                into.extend((!held.parts.is_empty()).then_some(held));
            }
        }
    }
    asked.extend(
        m.presses
            .iter()
            .filter(|p| p.found == Found::Pending)
            .map(|p| sending(p.name.clone(), &p.words)),
    );
    let live = landing(m);
    // A question older than the rounds shown, or one no window holds, is answered all the same.
    if answer.is_none() {
        answer = match last {
            Some(name) => Some(awaited(name)),
            None => live.is_some().then(|| Draft {
                at: asked_at(m),
                ..awaited(Question::Unheard)
            }),
        };
    }
    if let Some(answer) = &mut answer {
        let part = live.unwrap_or_else(|| {
            view! { Div "answerlanding" [view! { P "answerawaited" ["Waiting for an answer."] }] }
        });
        answer.parts.push(("live".to_owned(), part));
    }
    // A message with no time of its own stands at the one before it, or else where the conversation
    // opened, or where no window says that, at the tap that sent it.
    let mut before = payload(m)
        .and_then(|p| zone::ms(&p.opened))
        .unwrap_or_else(|| i64::try_from(m.tapped).unwrap_or(i64::MAX));
    let mut items: Vec<said::Item> = said.into_iter().map(|d| d.item(&mut before)).collect();
    // The talk grows only its last row, so a refusal stands before the questions still being answered.
    items.extend(refusals(m).map(|(draft, why)| said::Item {
        refused: Some(why),
        ..draft.item(&mut before)
    }));
    items.extend(asked.into_iter().chain(answer).map(|d| d.item(&mut before)));
    items
}

fn label(l: &Landing) -> String {
    match l {
        Landing::Thinking => "Thinking · ".to_owned(),
        Landing::Working(verb, n) => {
            let cap = suzatary_base::spelling::capitalised(phrase(verb));
            format!("{cap} · {n} checked · ")
        }
        Landing::Streaming(..) | Landing::Done => String::new(),
    }
}

fn phrase(verb: &str) -> &str {
    match verb {
        "search" => "searching mail",
        "show" => "reading a message",
        "todo_show" | "list_open_todos" => "reading todos",
        "briefing_delta" => "reading what changed",
        "context" => "reading notes",
        "propose_email" => "drafting an email",
        "repos_list" => "reading repositories",
        "repo_tree" | "repo_read" => "reading a repository",
        "repo_grep" => "searching a repository",
        "propose_patch" => "drafting a change",
        "propose_coding_session" => "drafting a coding session",
        "drive_list" => "reading Drive",
        "drive_read" => "reading a document",
        "junk_digest" => "reading Junk",
        "junk_show" => "reading a Junk message",
        v => v,
    }
}

/// When the question the box is answering was sent: its stored instant, in epoch milliseconds.
/// The box's stream can say it thinks before the window read holds that question, and the last
/// question held is then an older one, already answered.
fn asked_at(m: &Model) -> Option<i64> {
    let p = payload(m).filter(|p| owed_by_the_box(p) != ConversationState::Idle)?;
    p.turns
        .iter()
        .rfind(|t| matches!(t.who, Speaker::Person { .. }) && t.attempt == Attempt::Current)
        .and_then(|t| zone::ms(&t.at))
}

/// The answer while it is thought about or written, before any window holds it.
fn landing(m: &Model) -> Option<Node<Msg>> {
    let names = names(m);
    let landing = match &m.landing {
        Landing::Thinking | Landing::Working(..) => {
            let since = asked_at(m)?;
            vec![view! { P "answerstate" [chrome::clock(&m.id, &label(&m.landing), since)] }]
        }
        Landing::Streaming(blocks, tail) => vec![view! { Div "turnanswer streaming" [
            blocks.iter().map(|(sha, source)| {
                answer::block(match m.blocks.get(sha) {
                    Some(Reading::Val { v }) => Worded::drawn(source, v, names),
                    Some(Reading::Loading | Reading::Error { .. }) | None => Worded::source(source, names),
                })
            }).collect::<Vec<_>>(),
            (!tail.is_empty()).then(|| view! { Div "answertail" [described(tail)] }),
        ] }],
        Landing::Done => return None,
    };
    Some(view! { Div "answerlanding" [landing] })
}

/// Stop while the box answers, and the last answer asked again once it has.
fn place(m: &Model) -> Node<Msg> {
    let writes = writes(m);
    let stop = writes && running(m) && (m.pressed.stopping == Stopping::Sealed || !unsent(m));
    let offered = editable(m);
    let done = (m.landing == Landing::Done).then(|| view! { Div "answerdone" });
    let hidden = !stop && !offered;
    view! { Div "answerplace" {Hidden => hidden} [
        done,
        view! { Div "answercontrols" [
            stop.then(|| match m.pressed.stopping {
                Stopping::Free => view! { Button "stopanswer" {Type => "button"} @click(Msg::Stop) ["Stop"] },
                Stopping::Sealed => view! { Button "stopanswer" {Type => "button", Disabled => true} ["Stopping…"] },
            }),
            offered.then(|| vec![
                view! { Button "againbutton" {Type => "button"} @click(Msg::Regenerate) ["Regenerate"] },
                view! { Button "againbutton" {Type => "button"} @click(Msg::Edit) ["Edit question"] },
            ]),
        ] },
    ] }
}

/// A question pressed that no window holds, drawn from what the page itself sent.
fn sending(name: Question, words: &str) -> Draft {
    let turn = view! { Div "turnheld" {Data("who") => "person"} [
        view! { Div "turntext" [words] },
        view! { Div "turncontrols" [reply_to(words)] },
    ] };
    Draft {
        key: said::Key::Asked(name),
        by: said::reached(Some("Sending…".to_owned())),
        at: None,
        field: None,
        parts: vec![("opening".to_owned(), turn)],
        growing: false,
    }
}

fn transcript(m: &Model) -> Node<Msg> {
    let (problem, nothere, unplaced, earlier): (
        Option<String>,
        Option<String>,
        Vec<Node<Msg>>,
        bool,
    ) = match &m.held {
        Held::Loading | Held::Unheard if away(m) => {
            (None, Some(AWAY.to_owned()), Vec::new(), false)
        }
        Held::Loading | Held::Unheard => (None, None, Vec::new(), false),
        Held::Failed(e) => (Some(e.clone()), None, Vec::new(), false),
        Held::NotHere(lines, why) => (None, Some(not_here(*lines, why)), Vec::new(), false),
        Held::Refused(why) => (
            Some(format!("The box refused this topic: {why}.")),
            None,
            Vec::new(),
            false,
        ),
        Held::Loaded {
            grouped, problem, ..
        } => {
            let p = &grouped.payload;
            let unplaced = p
                .unplaced
                .iter()
                .map(|u| {
                    para(
                        "problem",
                        format!(
                            "proposal:{}/{} has no card: {}.",
                            p.id,
                            u.index,
                            crate::waiting::unheld(u.why)
                        ),
                    )
                })
                .collect();
            (problem.clone(), None, unplaced, older(m, p))
        }
    };
    let loaded = matches!(m.held, Held::Loaded { .. });
    let messages = messages(m);
    // A conversation that is not coming, which `nothere` then says, draws no loading picture.
    let coming =
        (matches!(m.held, Held::Loading | Held::Unheard) && !unfound(m) && nothere.is_none())
            .then(|| view! { Div "turnswait" [components::waiting(chrome::LOADING)] });
    let held = matches!(m.anchor, Anchor::Question(_));
    let talk = (loaded || !messages.is_empty()).then(|| said::view(&messages));
    view! { Div "transcriptcontent" [
        coming,
        view! { P "problem" {Hidden => problem.is_none()} [problem] },
        view! { P "nothere" {Hidden => nothere.is_none()} [nothere] },
        view! { Div "unplaced" [unplaced] },
        earlier.then(|| view! { Button "earlierbtn" {Type => "button", Disabled => m.keep} @click(Msg::Earlier) ["Earlier…"] }),
        talk,
        other_refusals(m),
        clock_off(m),
        place(m),
        view! { Div "answerroom" {Data("room") => if held { "held" } else { "free" }} },
        view! { Button "newanswerpill" {Type => "button", Hidden => !m.pill} @click(Msg::Pill) ["↓ new answer"] },
    ] }
}

/// The answer to a question said or edited: its line kept in the tab, or refused with why, its
/// words back in the box.
fn answered_said(
    m: &mut Model,
    spoken: Spoken,
    sealed: Result<runtime::Sealed, String>,
) -> Vec<Effect> {
    let line = match sealed {
        Ok(sealed) => sealed.line,
        Err(e) => {
            m.presses.failed(spoken.press, spoken.resent.as_deref());
            unanswered(m);
            let outs = match spoken.resent {
                None => m.composer.failed(spoken.into()),
                // The refused message holds them, and stands again.
                Some(line) => {
                    m.retried.remove(&line);
                    Vec::new()
                }
            };
            let mut effects = composed(m, outs);
            effects.push(Effect::Toast {
                words: e,
                kind: ToastKind::Error,
            });
            return effects;
        }
    };
    m.presses.sealed_into(spoken.press, line);
    let mut effects = match spoken.resent {
        None => {
            let outs = m.composer.sealed();
            composed(m, outs)
        }
        Some(line) => vec![acted(vec![line])],
    };
    effects.extend(find(m));
    effects
}

impl crate::shared::Shares for Conversation {
    fn shared(m: &mut Model) -> &mut crate::shared::Shared {
        m.cards.shared_mut()
    }

    fn unheard(m: &Model) -> &crate::shared::Shared {
        m.cards.shared()
    }

    fn heard(m: &mut Model, spoken: crate::shared::Heard) -> Vec<Effect> {
        m.cards.shared_mut().heard(spoken);
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::json;
    use viewtree::Runtime;
    use viewtree::Text;

    use super::*;

    fn frame() -> impl Strategy<Value = Frame> {
        prop_oneof![
            prop::sample::select(vec!["a", "b\n\n", "c"])
                .prop_map(|t| Frame::Delta { text: t.to_owned() }),
            (
                0usize..3,
                prop::sample::select(vec!["a", "ab\n\n", "b\n\n"])
            )
                .prop_map(|(n, s)| Frame::Block {
                    n,
                    sha: s.to_owned(),
                    source: s.to_owned()
                }),
            Just(Frame::Working {
                verb: "search".to_owned()
            }),
            Just(Frame::State {
                state: ConversationState::Thinking
            }),
            Just(Frame::State {
                state: ConversationState::Idle
            }),
            Just(Frame::Again),
            Just(Frame::Turn),
        ]
    }

    proptest! {
        #[test]
        fn the_streamed_blocks_and_tail_are_the_words_said(frames in proptest::collection::vec(frame(), 0..24)) {
            let mut landing = Landing::Done;
            let mut said = String::new();
            for f in frames {
                if let Frame::Delta { text } = &f {
                    if !matches!(landing, Landing::Streaming(..)) {
                        said.clear();
                    }
                    said.push_str(text);
                }
                landing = landing.step(f);
                if let Landing::Streaming(blocks, tail) = &landing {
                    let closed: String = blocks.iter().map(|(_, s)| s.as_str()).collect();
                    prop_assert_eq!(format!("{closed}{tail}"), said.clone());
                }
            }
        }
    }

    fn window(turns: usize) -> Msg {
        window_waiting(turns, &json!([]))
    }

    fn window_waiting(turns: usize, waiting: &serde_json::Value) -> Msg {
        window_in(turns, waiting, "idle")
    }

    fn window_in(turns: usize, waiting: &serde_json::Value, state: &str) -> Msg {
        window_again(turns, waiting, state, &serde_json::Value::Null)
    }

    fn window_again(
        turns: usize,
        waiting: &serde_json::Value,
        state: &str,
        again: &serde_json::Value,
    ) -> Msg {
        window_with_files(turns, waiting, state, again, 0)
    }

    fn window_with_files(
        turns: usize,
        waiting: &serde_json::Value,
        state: &str,
        again: &serde_json::Value,
        files: usize,
    ) -> Msg {
        let attachments: Vec<_> = (0..files)
            .map(|f| json!({"id": format!("{f:064x}"), "media_type": "image/jpeg", "name": format!("f{f}.jpg"), "private": ""}))
            .collect();
        let rows: Vec<_> = (0..turns)
            .map(|i| json!({"index": i, "text": format!("t{i}"), "at": "2026-09-15T09:00:00", "attempt": "current", "gone": null,
                "who": "person", "references": [], "attachments": if i + 1 == turns { json!(attachments) } else { json!([]) },
                "queued": state != "idle" && i + 1 == turns}))
            .collect();
        let rounds: Vec<_> = (0..turns)
            .map(|i| json!({"key": i, "opening": i, "trace": [], "answer": null, "proposals": [], "earlier": []}))
            .collect();
        let body = json!({"type": "Read", "about": "Asked", "payload": {"read": {"id": "c", "title": "", "model": "", "opened": "", "turns": rows,
            "lines": (0..turns).map(|i| format!("{i:064x}")).collect::<Vec<_>>(),
            "proposals": [], "unplaced": [], "waiting": waiting, "state": state, "first": 0, "total": turns, "again": again, "rounds": rounds}, "html": {}, "drawn": []}});
        Msg::Host(Box::new(Input::Held {
            whose: viewtree::Whose::Outside,
            at: None,
            ask: Hold::Window,
            reading: Reading::Val {
                v: Answer::Done {
                    body: Text::printed(&body),
                },
            },
            behind: None,
        }))
    }

    /// `msg` stepped, and every slice the page asks for after it answered: what it drew, and the
    /// effects of the last step.
    fn drawn_whole(rt: &mut Runtime<Conversation>, msg: Msg) -> (String, Vec<Effect>) {
        let (mut patches, mut all) = rt.step(msg);
        while slicing(rt) {
            let (drawn, more) = rt.step(Msg::Host(Box::new(Input::Answered {
                ask: Ask::Slice,
                answer: Answer::Done {
                    body: Text::printed(&serde_json::Value::Null),
                },
            })));
            patches.extend(drawn);
            all.extend(more);
        }
        let drawn = String::from_utf8_lossy(&viewtree::patch::encode(&patches)).into_owned();
        (drawn, all)
    }

    fn acts(effects: &[Effect]) -> Vec<Vec<String>> {
        effects
            .iter()
            .filter_map(|e| match e {
                Effect::Other(AppEffect::Core {
                    question: runtime::Core::Acted { lines },
                    ..
                }) => Some(lines.clone()),
                _ => None,
            })
            .collect()
    }

    /// The answer's row stands under the question, and a row above it waits unless its write is
    /// answered.
    #[test]
    fn a_question_that_says_it_is_kept_is_sealed_unanswered_no_longer() {
        let line = format!("{:064x}", 0);
        let mut rt = page();
        let unsent = json!([{"line": line, "ruling": {"type": "Unsent"}}]);
        drawn_whole(&mut rt, window_waiting(1, &unsent));
        assert_eq!(Conversation::sealed(rt.model()).unanswered.len(), 1);
        for why in [
            json!({"type": "Trust"}),
            json!({"type": "Later", "why": "full"}),
        ] {
            let waiting = json!([{"line": line, "ruling": why}]);
            drawn_whole(&mut rt, window_waiting(1, &waiting));
            assert!(Conversation::sealed(rt.model()).unanswered.is_empty());
        }
    }

    /// Only the window knows which words an open conversation lacks, so the box's return asks
    /// for it, moved or not.
    #[test]
    fn back_in_reach_the_page_asks_for_the_words_it_lacks() {
        let mut rt = page();
        drawn_whole(&mut rt, window(1));
        let lacking = Msg::Host(Box::new(Input::Held {
            whose: viewtree::Whose::Outside,
            at: None,
            ask: Hold::Window,
            reading: Reading::Val {
                v: Answer::Done {
                    body: Text::printed(&json!({"type": "NotHere", "lines": 1, "why": "no reach"})),
                },
            },
            behind: None,
        }));
        drawn_whole(&mut rt, lacking);
        let ask = Stream::Conversation;
        stepped(&mut rt, Msg::Host(Box::new(Input::Lost { ask })));
        let back = stepped(&mut rt, Msg::Host(Box::new(Input::Opened { ask })));
        assert!(
            back.iter()
                .any(|e| matches!(e, Effect::Other(AppEffect::AgainWindow { .. }))),
            "{back:?}"
        );
    }

    /// An own line's words are a function of the box's last ruling on it and of whether the box
    /// can be reached: never "queued" for a line the box does not hold, and a refusal's words
    /// stay reachable until the person acts on them, in the composer where it is empty, else
    /// beside the transcript until dismissed.
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one law's cases: each ruling, the connection, and a refusal's words"
    )]
    fn an_own_line_s_words_are_its_ruling_and_the_connection() {
        let line = format!("{:064x}", 1);
        let why = "it is dated 600 s ahead of the box's clock";
        let mut rt = page();
        let later = json!([{"line": line, "ruling": {"type": "Later", "why": why}}]);
        let (drawn, _) = drawn_whole(&mut rt, window_waiting(2, &later));
        assert!(drawn.contains("t1"), "the turns are drawn: {}", drawn.len());
        assert!(drawn.contains(&format!("Not taken yet: {why}")), "{drawn}");
        assert_eq!(
            drawn.matches("Not taken yet").count(),
            1,
            "on its own turn alone"
        );

        let mut rt = page();
        let unsent = json!([{"line": line, "ruling": {"type": "Unsent"}}]);
        let (drawn, _) = drawn_whole(&mut rt, window_waiting(2, &unsent));
        assert!(drawn.contains("Sending…"), "{drawn}");
        let lost = Msg::Host(Box::new(Input::Lost {
            ask: Stream::Conversation,
        }));
        let (drawn, _) = drawn_whole(&mut rt, lost);
        assert!(drawn.contains("the box cannot be reached"), "{drawn}");
        let opened = Msg::Host(Box::new(Input::Opened {
            ask: Stream::Conversation,
        }));
        let (drawn, effects) = drawn_whole(&mut rt, opened);
        assert!(drawn.contains("Sending…"), "{drawn}");
        assert!(
            effects
                .iter()
                .any(|e| matches!(e, Effect::Other(AppEffect::Sync))),
            "back, it hands over"
        );

        // A queued turn the box holds thinks; one only this device holds reads idle.
        let only_here = json!([{"line": format!("{:064x}", 1), "ruling": {"type": "Unsent"}}]);
        for (waiting, thinks) in [(json!([]), true), (only_here, false)] {
            let mut rt = page();
            let (drawn, _) = drawn_whole(&mut rt, window_in(2, &waiting, "queued"));
            assert_eq!(drawn.contains("Thinking"), thinks, "{waiting}: {drawn}");
            // The stream says the box thinks: a clock already drawn stands, and none starts.
            let thinking = said(&json!({"kind": "state", "state": "thinking"}));
            let (drawn, _) = drawn_whole(&mut rt, thinking);
            assert!(!drawn.contains("Thinking"), "{waiting}: {drawn}");
        }

        let nine = format!("{:064x}", 9);
        let question = json!({"type": "Question", "text": "Is the permit due?", "references": ["todo:life/permit"], "files": [], "attachments": []});
        let refused = |words: &serde_json::Value| json!([{"line": nine, "ruling": {"type": "Refused", "why": "say something", "words": words}}]);
        let read_draft = |rt: &mut Runtime<Conversation>| {
            rt.step(Msg::Host(Box::new(Input::Held { whose: viewtree::Whose::Outside, at: None,
                ask: Hold::Draft,
                reading: Reading::Val {
                    v: Answer::Done {
                        body: Text::printed(&json!({"draft": {"text": "", "references": [], "files": [], "attachments": []}, "others": []})),
                    },
                },
                behind: None,
            })))
        };

        // Not before the draft is read: an unread composer is no empty one.
        let mut rt = page();
        let (_, effects) = drawn_whole(&mut rt, window_waiting(2, &refused(&question)));
        assert!(acts(&effects).is_empty(), "the draft is not read yet");
        let (_, effects) = read_draft(&mut rt);
        assert_eq!(
            acts(&effects),
            [vec![nine.clone()]],
            "placed and acted on once the draft is read"
        );

        // Two pages over one draft both place the question and both act: the words stand in both
        // composers, the same write to the device's draft twice, and acting is a join of names.
        let keeps = |effects: &[Effect]| -> Vec<serde_json::Value> {
            effects
                .iter()
                .filter_map(|e| match e {
                    Effect::Other(AppEffect::SetRegister { value, .. }) => Some(value.clone()),
                    _ => None,
                })
                .collect()
        };
        let pages: Vec<(String, Vec<Effect>)> = (0..2)
            .map(|_| {
                let mut rt = page();
                read_draft(&mut rt);
                drawn_whole(&mut rt, window_waiting(2, &refused(&question)))
            })
            .collect();
        for (drawn, effects) in &pages {
            assert!(
                drawn.contains("Is the permit due?") && drawn.contains("todo:life/permit"),
                "{drawn}"
            );
            assert_eq!(
                acts(effects),
                [vec![nine.clone()]],
                "acted on once by each page"
            );
        }
        assert_eq!(
            keeps(&pages[0].1),
            keeps(&pages[1].1),
            "the same write to the device's draft"
        );

        // A title is never placed and never acted on without the person: it stays on the refusal.
        let mut rt = page();
        read_draft(&mut rt);
        let title = json!({"type": "Title", "title": "Permits"});
        let (drawn, effects) = drawn_whole(&mut rt, window_waiting(2, &refused(&title)));
        assert!(acts(&effects).is_empty(), "no act without the person");
        assert!(
            rt.model().renaming.is_none() && rt.model().composer.takes_back(),
            "placed nowhere"
        );
        assert!(drawn.contains("Permits"), "{drawn}");

        // Where the person has typed since, the words stay on the refusal until dismissed.
        let mut rt = page();
        read_draft(&mut rt);
        rt.step(Msg::Composer(composer::Ev::Typed(
            "something else".to_owned(),
        )));
        let (drawn, effects) = drawn_whole(&mut rt, window_waiting(2, &refused(&question)));
        assert!(
            acts(&effects).is_empty(),
            "the composer holds the person's words"
        );
        assert!(
            drawn.contains("The box refused what you wrote: say something"),
            "{drawn}"
        );
        let (_, effects) = drawn_whole(&mut rt, Msg::Dismissed(nine.clone()));
        assert_eq!(acts(&effects), [vec![nine]], "dismissed is acted on");
    }

    fn sealings(effects: &[Effect]) -> Vec<runtime::Sealing> {
        effects
            .iter()
            .filter_map(|e| match e {
                Effect::Other(AppEffect::Core {
                    question: runtime::Core::Line { line },
                    ..
                }) => Some(line.clone()),
                _ => None,
            })
            .collect()
    }

    fn drawn(turns: usize) -> Vec<String> {
        (0..turns).map(|i| format!("{i:064x}")).collect()
    }

    /// A rewind names the question the person chose by its line, never "the last one", and rests
    /// on the lines drawn: an edit begun on turn 1 asks turn 1 again in the new words, though the
    /// conversation moved on before Send; a regenerate asks the turn the box would ask again, as
    /// it was.
    #[test]
    fn a_rewind_names_the_question_the_person_chose() {
        let mut rt = page();
        rt.step(window_again(2, &json!([]), "idle", &json!(1)));
        rt.step(Msg::Edit);
        rt.step(window_again(3, &json!([]), "idle", &json!(2)));
        rt.step(Msg::Composer(composer::Ev::Typed(
            "t1, put better".to_owned(),
        )));
        let (_, effects) = rt.step(Msg::Composer(composer::Ev::Send));
        assert_eq!(
            sealings(&effects),
            [runtime::Sealing::Again {
                conversation: "c".to_owned(),
                question: format!("{:064x}", 1),
                how: runtime::AskedAgain::Edit {
                    say: runtime::Asking {
                        text: "t1, put better".to_owned(),
                        references: Vec::new(),
                        files: Vec::new(),
                    },
                    keeps: Vec::new(),
                },
                seen: drawn(3),
            }]
        );

        let mut rt = page();
        rt.step(window_again(3, &json!([]), "idle", &json!(2)));
        let (_, effects) = rt.step(Msg::Regenerate);
        assert_eq!(
            sealings(&effects),
            [runtime::Sealing::Again {
                conversation: "c".to_owned(),
                question: format!("{:064x}", 2),
                how: runtime::AskedAgain::Regenerate,
                seen: drawn(3),
            }]
        );
    }

    /// An erasure names the line the page drew for the turn, never the turn's index, which
    /// another writer's line can move.
    #[test]
    fn an_erasure_names_the_line_drawn_for_the_turn() {
        let mut rt = page();
        rt.step(window_again(3, &json!([]), "idle", &json!(2)));
        rt.step(Msg::Erasing(Some(1)));
        let (_, effects) = rt.step(Msg::Erase(1));
        assert_eq!(
            sealings(&effects),
            [runtime::Sealing::Erase {
                conversation: "c".to_owned(),
                lines: vec![format!("{:064x}", 1)],
            }]
        );
        assert_eq!(rt.model().erasing, None, "the confirm closes");
    }

    /// An erase the box refuses for good leaves the words as the box holds them: the turn is
    /// no longer drawn as being erased, the refusal is named, and Erase can be pressed again.
    #[test]
    fn a_refused_erase_does_not_read_as_erased() {
        let declined = json!([{"line": format!("{:064x}", 1), "ruling": {"type": "Declined", "why": "no", "act": "erase", "own": format!("{:064x}", 9)}}]);
        let mut rt = page();
        let (pressed, _) = drawn_whole(&mut rt, window(3));
        assert!(!pressed.contains("Erasing…"));
        rt.step(Msg::Erasing(Some(1)));
        let (erasing, _) = drawn_whole(&mut rt, Msg::Erase(1));
        assert!(erasing.contains("Erasing…"), "the press shows at once");
        let (refused, _) = drawn_whole(&mut rt, window_waiting(3, &declined));
        assert!(!refused.contains("Erasing…"), "{refused}");
        assert!(
            refused.contains("The box did not take your Erase: no."),
            "{refused}"
        );
        assert!(rt.model().pressed.erased.is_empty());
        rt.step(Msg::Erasing(Some(1)));
        let (_, again) = rt.step(Msg::Erase(1));
        assert_eq!(sealings(&again).len(), 1, "Erase can be pressed again");
    }

    /// The box rewrites its lines, or refuses one of this device's: a turn goes, so the later
    /// window counts fewer turns than the page holds, and the page draws it.
    #[test]
    fn a_later_window_is_drawn_though_it_counts_fewer_turns() {
        let mut rt = page();
        drawn_whole(&mut rt, window(3));
        drawn_whole(&mut rt, window(2));
        assert_eq!(payload(rt.model()).map(|p| p.total), Some(2));
    }

    /// Each Stop is a line the box keeps for good, so a press while one waits seals none, and the
    /// answer ending frees the button for the next answer.
    #[test]
    fn a_second_stop_seals_no_second_stop() {
        let mut rt = page();
        rt.step(window_in(2, &json!([]), "queued"));
        let (_, first) = rt.step(Msg::Stop);
        assert_eq!(sealings(&first).len(), 1);
        let (_, second) = rt.step(Msg::Stop);
        assert!(sealings(&second).is_empty(), "{:?}", sealings(&second));
        rt.step(window_in(2, &json!([]), "idle"));
        rt.step(window_in(2, &json!([]), "queued"));
        let (_, next) = rt.step(Msg::Stop);
        assert_eq!(sealings(&next).len(), 1, "a later answer can be stopped");
    }

    /// An edit's question the box refused comes back as an edit of the question it edited: in the
    /// composer's editing mode, so Send seals a fresh `Again` and its question, never a plain one.
    #[test]
    fn a_refused_edit_comes_back_as_an_edit() {
        let edit = json!({"type": "Edit", "question": format!("{:064x}", 1), "text": "t1, put better",
            "references": [], "files": [], "attachments": []});
        let waiting = json!([{"line": format!("{:064x}", 9), "ruling": {"type": "Refused", "why": "say something", "words": edit}}]);
        let mut rt = page();
        rt.step(Msg::Host(Box::new(Input::Held { whose: viewtree::Whose::Outside, at: None,
            ask: Hold::Draft,
            reading: Reading::Val {
                v: Answer::Done {
                    body: Text::printed(&json!({"draft": {"text": "", "references": [], "files": [], "attachments": []}, "others": []})),
                },
            },
            behind: None,
        })));
        drawn_whole(&mut rt, window_waiting(2, &waiting));
        assert!(rt.model().composer.editing(), "taken back as an edit");
        let (_, effects) = rt.step(Msg::Composer(composer::Ev::Send));
        assert!(
            matches!(sealings(&effects).as_slice(), [runtime::Sealing::Again { question, how: runtime::AskedAgain::Edit { .. }, .. }] if *question == format!("{:064x}", 1)),
            "{:?}",
            sealings(&effects)
        );
    }

    proptest! {
        /// An edit keeps the files of the question it edits unless the person removes them: for
        /// any turn's files and any edit of its words, what is sealed keeps each file not removed,
        /// in the turn's order.
        #[test]
        fn an_edit_seals_the_question_s_files_less_those_removed(
            files in 0usize..4,
            removed in proptest::collection::btree_set(0usize..4, 0..4),
            words in proptest::sample::select(vec!["", "t1, put better"]),
        ) {
            let mut rt = page();
            rt.step(window_with_files(2, &json!([]), "idle", &json!(1), files));
            rt.step(Msg::Edit);
            for f in &removed {
                rt.step(Msg::Composer(composer::Ev::Unfiled(format!("{f:064x}"))));
            }
            rt.step(Msg::Composer(composer::Ev::Typed(words.to_owned())));
            let (_, effects) = rt.step(Msg::Composer(composer::Ev::Send));
            let kept: Vec<String> = (0..files).filter(|f| !removed.contains(f)).map(|f| format!("{f:064x}")).collect();
            let sealed = sealings(&effects);
            if words.is_empty() && kept.is_empty() {
                prop_assert!(sealed.is_empty(), "nothing to send seals nothing");
            } else {
                let [runtime::Sealing::Again { how: runtime::AskedAgain::Edit { keeps, .. }, .. }] = sealed.as_slice() else {
                    return Err(TestCaseError::fail(format!("one edit sealed: {sealed:?}")));
                };
                prop_assert_eq!(keeps, &kept);
            }
        }
    }

    fn scrolled(at: &str) -> Msg {
        let body = json!({"by": "reader", "at": at});
        Msg::Host(Box::new(Input::Held {
            whose: viewtree::Whose::Outside,
            at: None,
            ask: Hold::Scroll,
            reading: Reading::Val {
                v: Answer::Done {
                    body: Text::printed(&body),
                },
            },
            behind: None,
        }))
    }

    fn scrolls(effects: &[Effect]) -> bool {
        effects.iter().any(|e| matches!(e, Effect::Scroll { .. }))
    }

    fn slicing(rt: &Runtime<Conversation>) -> bool {
        rt.active().get(&Slot::Asked(Ask::Slice)).is_some()
    }

    fn stepped(rt: &mut Runtime<Conversation>, msg: Msg) -> Vec<Effect> {
        let mut out = rt.step(msg).1;
        while slicing(rt) {
            out.extend(
                rt.step(Msg::Host(Box::new(Input::Answered {
                    ask: Ask::Slice,
                    answer: Answer::Done {
                        body: Text::printed(&serde_json::Value::Null),
                    },
                })))
                .1,
            );
        }
        out
    }

    /// A question sent while the window is still being read (a conversation the device is pulling)
    /// is on the page at once, and stays until the window holds it.
    #[test]
    fn a_question_sent_before_the_window_lands_is_drawn() {
        let mut rt = page();
        rt.step(Msg::Composer(composer::Ev::Typed(
            "Is the permit due?".to_owned(),
        )));
        let (drawn, _) = drawn_whole(&mut rt, Msg::Composer(composer::Ev::Send));
        assert!(drawn.contains("Is the permit due?"), "{drawn}");
        assert!(drawn.contains("Sending…"), "{drawn}");
        for read_before_the_line_was_kept in [window(0), window(2)] {
            rt.step(read_before_the_line_was_kept);
            let drawn = transcript(rt.model()).words();
            assert!(drawn.contains("Is the permit due?"), "{drawn}");
        }
    }

    fn page() -> Runtime<Conversation> {
        let context = Context {
            ..Context::writer(runtime::Keys::Touch)
        };
        let at = At::Page {
            id: "c".to_owned(),
            focus: false,
            at: None,
        };
        Runtime::<Conversation>::start(Flags { context, at }).0
    }

    /// Send pressed before the first read lands: the window that holds the turn draws no round
    /// until a slice, so the words stay in their bubble until the step that draws it.
    #[test]
    fn a_question_sent_before_the_first_read_never_leaves_the_conversation() {
        for read_first in [false, true] {
            sent_before_the_first_read(read_first);
        }
    }

    fn sent_before_the_first_read(read_first: bool) {
        let mut rt = page();
        rt.step(Msg::Composer(composer::Ev::Typed("t0".to_owned())));
        let (_, effects) = rt.step(Msg::Composer(composer::Ev::Send));
        let ask = effects
            .iter()
            .find_map(|e| match e {
                Effect::Other(AppEffect::Core {
                    ask: ask @ Ask::Said(_),
                    ..
                }) => Some(ask.clone()),
                _ => None,
            })
            .expect("a Send seals a line");
        let sealed = json!({"conversation": "c", "line": format!("{:064x}", 0)});
        let sealed = Msg::Host(Box::new(Input::Answered {
            ask,
            answer: Answer::Done {
                body: Text::printed(&sealed),
            },
        }));
        let slice = Msg::Host(Box::new(Input::Answered {
            ask: Ask::Slice,
            answer: Answer::Done {
                body: Text::printed(&serde_json::Value::Null),
            },
        }));
        let mut answers = [("sealed", sealed), ("read", window(1))];
        if read_first {
            answers.reverse();
        }
        let drawn = |rt: &Runtime<Conversation>| format!("{:?}", Conversation::view(rt.model()));
        for (step, msg) in answers.into_iter().chain([("sliced", slice)]) {
            rt.step(msg);
            let page = drawn(&rt);
            assert!(page.contains("t0"), "{step}: the question is gone: {page}");
        }
        assert!(!drawn(&rt).contains("Sending"), "drawn as a turn");
    }

    /// A reading asks for no second window: the host holds a newest window from its first turn
    /// (`web/src/pages/local.ts`), so a turn the box adds grows it instead of sliding the oldest out.
    #[test]
    fn a_reading_asks_for_no_second_window() {
        let mut rt = page();
        let from = |rt: &Runtime<Conversation>| match rt.active().get(&Slot::Held(Hold::Window)) {
            Some(runtime::Sub::Watch {
                local: Local::Window { window, .. },
            }) => window.from,
            other => panic!("the window is read: {other:?}"),
        };
        assert_eq!(from(&rt), None, "the first window starts where it is");
        rt.send(window(3));
        assert_eq!(from(&rt), None, "and stays there, for the host holds it");
        let grown = rt.send(window(4));
        assert_eq!(from(&rt), None);
        assert_eq!(grown.subs, Vec::new(), "a turn more asks nothing again");
    }

    fn said(frame: &serde_json::Value) -> Msg {
        Msg::Host(Box::new(Input::Heard {
            whose: viewtree::Whose::Outside,
            at: None,
            id: String::new(),
            ask: Stream::Conversation,
            frame: frame.to_string(),
        }))
    }

    /// A block of the answer streaming in is rendered by the box while the answer streams, and is
    /// read no more once the answer is whole.
    #[test]
    fn a_block_is_read_only_while_its_answer_streams() {
        let mut rt = page();
        let block = Slot::Held(Hold::Block("s".to_owned()));
        rt.send(said(&json!({"kind": "delta", "text": "a\n\n"})));
        assert_eq!(
            rt.active().get(&block),
            None,
            "an open block is not rendered"
        );
        rt.send(said(
            &json!({"kind": "block", "n": 0, "sha": "s", "source": "a\n\n"}),
        ));
        assert!(matches!(
            rt.active().get(&block),
            Some(runtime::Sub::Hold { .. })
        ));
        rt.send(said(&json!({"kind": "turn"})));
        assert_eq!(rt.active().get(&block), None, "a whole answer reads none");
    }

    #[test]
    fn a_new_answer_never_moves_a_reader_who_scrolled_up() {
        let mut rt = page();
        assert!(
            scrolls(&stepped(&mut rt, window(1))),
            "the first window opens at the newest turn"
        );
        assert!(
            scrolls(&stepped(&mut rt, window(2))),
            "a reader at the end stays there"
        );
        rt.step(scrolled("above"));
        assert!(
            !scrolls(&stepped(&mut rt, window(3))),
            "a reader above is not moved"
        );
        assert!(
            !rt.model().pill,
            "a question from elsewhere is the library's to tell"
        );
        rt.step(Msg::Composer(composer::Ev::Typed("t3".to_owned())));
        stepped(&mut rt, Msg::Composer(composer::Ev::Send));
        rt.step(scrolled("above"));
        assert!(!scrolls(&stepped(&mut rt, window(4))));
        assert!(
            rt.model().pill,
            "the answer to a question asked here is offered"
        );
        rt.step(scrolled("bottom"));
        assert!(!rt.model().pill);
        assert!(
            scrolls(&stepped(&mut rt, window(5))),
            "back at the end, the end is followed again"
        );
    }
}
