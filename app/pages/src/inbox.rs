//! The Inbox: what waits on the owner, ascending in urgency, then what was settled today. A row
//! this app cannot resolve is plain text with no control.

use crate::held;
use crate::pile::{self, Item, Stands};
use crate::waiting::Standing;
use prodrome_json::FromJson;
use suzatary_topics::wire::topics::{ProposalState, UnplacedProposal};
use ts_rs::TS;
use viewtree::Attr::{Class, Data};
use viewtree::node::slot;
use viewtree::state::ObjectKey;
use viewtree::{Node, Program, view};

use crate::card::{self, Cards, Drawn, Placed};
use crate::chrome::{self, Chrome, Masthead, Shape, Status, link, para};

use crate::named::Known;
use crate::places::Place;
use crate::restore::{self, Ends, Restore, Restoring};
use crate::runtime::{self, Context, Listening};
use crate::settings::Section;
use crate::shared::{Shared, Shares, Stance};
use crate::waiting::{CHAINS, Readings, Reply, Row, Waiting, Watched, unheld};
use crate::zone::{self, Today};
use components::{Disclosure, Fold, Folds};
use prosopon::{Slot, watch};
use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "InboxFlags")]
pub struct Flags {
    pub context: Context,
    pub open: String,
    #[ts(type = "number")]
    pub now: i64,
}

#[derive(Debug, Clone, PartialEq, PartialOrd, Ord, Eq)]
pub enum Hold {
    Rows(Watched),
    Card(card::Held),
    Titles,
    Subject(String),
    Shelf,
    Rested,
}

viewtree::kinded!(Hold: Rows, Card, Titles, Subject, Shelf, Rested);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Card(card::Asking),
    Day,
}

viewtree::kinded!(Ask: Card, Day);
pub(crate) type Effect = runtime::Effect<Ask>;
pub(crate) type Input = runtime::Input<Hold, Ask>;

/// Reached unfolds its Setup row and scrolls to it once; it stays marked while the page reads.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Opening {
    None,
    Pending(String),
    Scrolled(String),
}

impl Opening {
    fn key(&self) -> Option<&str> {
        match self {
            Opening::None => None,
            Opening::Pending(k) | Opening::Scrolled(k) => Some(k),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Model {
    context: Context,
    readings: Readings,
    cards: Cards,
    known: Known,
    today: Today,
    folds: Folds<Group, 2>,
    opening: Opening,
    restore: Restore,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Host(Box<Input>),
    Card(card::Key, card::Ev),
    Fold(Group, Fold),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Setup,
    Settled,
}

impl fmt::Display for Group {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Group::Setup => "setup",
            Group::Settled => "settled",
        })
    }
}

impl FromStr for Group {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, ()> {
        match s {
            "setup" => Ok(Group::Setup),
            "settled" => Ok(Group::Settled),
            _ => Err(()),
        }
    }
}

#[derive(Debug)]
pub enum Inbox {}

impl Program for Inbox {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = Flags;
    type Slot = Slot<Hold, Ask>;
    type Sub = runtime::Sub;

    fn init(flags: Flags) -> (Model, Vec<Effect>) {
        let readings = Readings::of(&CHAINS);
        let model = Model {
            context: flags.context,
            readings,
            cards: Cards::default(),
            known: Known::default(),
            today: Today::at(flags.now),
            folds: Folds::new(),
            opening: if flags.open.is_empty() {
                Opening::None
            } else {
                Opening::Pending(flags.open)
            },
            restore: Restore::new("inbox".to_owned(), Ends::Top, Vec::new()),
        };
        (model, Vec::new())
    }

    crate::runtime::holds_input!();

    fn unanswered(m: &Model) -> BTreeSet<ObjectKey> {
        let rows = m.readings.rows();
        let drawn = rows.iter().filter_map(|r| r.card().map(|(_, row)| row));
        m.cards.unended(|k| m.readings.card(k), drawn).collect()
    }

    fn subscriptions(m: &Model) -> Listening<Hold, Ask> {
        let [places, resting] = Restore::watching();
        let rows = m.readings.rows();
        let sources = crate::named::once(rows.iter().flat_map(|r| match r {
            Row::Card(_, _, card) => card.row.sources.clone(),
            Row::Unresolved(_) => Vec::new(),
        }));
        let cards = m
            .cards
            .listening(rows.iter().filter_map(|r| r.card()), Hold::Card, Ask::Card);
        m.readings
            .listening(Hold::Rows)
            .chain(cards)
            .chain(Known::listening(&sources, Hold::Titles, Hold::Subject))
            .chain([
                watch(Hold::Shelf, places),
                watch(Hold::Rested, resting),
                m.today.ends(&m.context.offsets, Ask::Day),
            ])
            .collect()
    }

    fn update(m: &mut Model, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Host(input) => match *input {
                Input::Context(c) => {
                    m.context = c;
                    Vec::new()
                }
                Input::Held { ask, reading, .. } => match ask {
                    Hold::Rows(w) => {
                        m.readings.held(w, reading);
                        listed(m)
                    }
                    Hold::Card(held) => {
                        let opening = matches!(held, card::Held::Opening);
                        m.cards.held(held, reading);
                        if opening { listed(m) } else { Vec::new() }
                    }
                    Hold::Titles => {
                        m.known.hear_titles(reading);
                        Vec::new()
                    }
                    Hold::Subject(of) => {
                        m.known.hear_subject(&of, reading);
                        Vec::new()
                    }
                    Hold::Shelf => {
                        let restoring = m.restore.shelf(reading);
                        restored(m, restoring)
                    }
                    Hold::Rested => m.restore.rested(reading),
                },
                Input::Answered {
                    ask: Ask::Day,
                    answer,
                } => {
                    m.today.heard(answer);
                    Vec::new()
                }
                Input::Answered {
                    ask: Ask::Card(card::Asking::Rest),
                    ..
                } => {
                    m.cards.shared_mut().more();
                    listed(m)
                }
                Input::Answered {
                    ask: Ask::Card(ask),
                    answer,
                } => {
                    let readings = &m.readings;
                    let outs = m.cards.asked(ask, answer, |k| readings.card(k));
                    out(outs)
                }
                Input::Moved { .. } | Input::Kept { .. } => Vec::new(),
                Input::Changed { ask, .. }
                | Input::Heard { ask, .. }
                | Input::Opened { ask }
                | Input::Lost { ask } => match ask {},
            },
            Msg::Card(key, ev) => {
                let rows = m.readings.rows();
                match row_of(&rows, &key).cloned() {
                    Some(row) => {
                        let outs = m.cards.update(&key, &row, ev, card::Value::Once);
                        let mut effects = out(outs);
                        effects.extend(folded(m));
                        effects
                    }
                    None => Vec::new(),
                }
            }
            Msg::Fold(group, to) => {
                m.folds.set(group, to).ok();
                folded(m)
            }
        }
    }

    fn view(m: &Model) -> Node<Msg> {
        let problems = m.readings.problems();
        let problem = (!problems.is_empty()).then(|| problems.join(" "));
        // Nothing of the list is drawn while a reading is out, so what is drawn first stays where it is.
        let (state, waiting, status, listed) = match drawn(m) {
            Reply::Asking => (
                "Asking",
                String::new(),
                if problem.is_none() {
                    Status::Waiting
                } else {
                    Status::Quiet
                },
                Vec::new(),
            ),
            Reply::Answered(rows) => {
                let (waiting, listed) = answered(m, &rows, problem.is_none());
                ("Answered", waiting, Status::Quiet, listed)
            }
        };
        let legend = match &problem {
            Some(_) => "Something did not answer, so this may not be everything.".to_owned(),
            None => waiting,
        };
        let chrome = Chrome {
            class: "inboxpage",
            title: "Inbox".to_owned(),
            masthead: Masthead::Destination,
            width: crate::chrome::Width::Column,
            back: None,
            legend: Some(legend),
            now: Vec::new(),
            shape: Shape::Cards,
        };
        // The problem's slot holds its place, so the cards below are never drawn anew.
        let body = vec![
            slot(problem.map(|p| para("problem", p))),
            view! { Div "proposals" {Data("box") => state} => listed },
            m.cards.shared().foot(),
        ];
        chrome::page(chrome, status, body)
    }
}

/// The rows, once the page also knows which of them are answered.
fn drawn(m: &Model) -> Reply<'_> {
    if m.cards.shared().away() {
        Reply::Asking
    } else {
        m.readings.reply()
    }
}

fn answered(m: &Model, rows: &[Row<'_>], whole: bool) -> (String, Vec<(String, Node<Msg>)>) {
    let mut open = Vec::new();
    let mut kept = Vec::new();
    for &row in rows {
        match row {
            Row::Card(w, conversation, drawn) => {
                let card = &drawn.row;
                let key = card::Key::of(conversation.id, card);
                match spot(card.state, m.cards.shared().stance(card)) {
                    Spot::Open => open.push(row),
                    Spot::Pile(way) => kept.push(kept_item(w, key, way)),
                }
            }
            Row::Unresolved(_) => open.push(row),
        }
    }
    let rows = open;
    let (work, setup): (Vec<Row<'_>>, Vec<Row<'_>>) = rows.iter().partition(|r| !r.setup());
    let unplaced = m.readings.unplaced();
    let owed = rows.len() + unplaced.len();
    let all = m.readings.all();
    let settled =
        crate::waiting::settled_on(&all, m.today.day(&m.context.offsets), &m.context.offsets);
    let unreadable: Vec<Waiting<'_>> = all
        .iter()
        .copied()
        .filter(|w| matches!(w.standing(), Standing::Unreadable(_)))
        .collect();
    // Keyed by card, never drawn again: a secret's field holds its words in the DOM alone.
    let listed: Vec<(String, Node<Msg>)> = if owed == 0 {
        whole
            .then(|| ("nothing".to_owned(), chrome::empty("Nothing is waiting on you. Changes the triage agent and the secretary propose appear here.")))
            .into_iter()
            .collect()
    } else {
        work.iter()
            .map(|r| (field(*r), row(m, *r)))
            .chain(setup_row(m, &setup).map(|n| ("setup".to_owned(), n)))
            .collect()
    };
    let sections = [
        ("unplaced", unplaced_section(&unplaced)),
        ("unreadable", unreadable_section(&unreadable)),
        ("settled", settled_section(m, kept, &settled)),
    ]
    .into_iter()
    .filter_map(|(k, n)| n.map(|n| (k.to_owned(), n)));
    (
        waiting_sentence(owed - setup.len(), setup.len()),
        listed.into_iter().chain(sections).collect(),
    )
}

fn row_of<'a>(
    rows: &[Row<'a>],
    key: &card::Key,
) -> Option<&'a suzatary_topics::wire::topics::ProposalRow> {
    rows.iter().find_map(|r| match r {
        Row::Card(_, c, drawn) if card::Key::of(c.id, &drawn.row) == *key => Some(&drawn.row),
        Row::Card(..) | Row::Unresolved(_) => None,
    })
}

/// What the page does once its list is drawn, or drawn with more.
fn listed(m: &mut Model) -> Vec<Effect> {
    let mut effects = seen(m);
    effects.extend(placed(m));
    effects
}

fn seen(m: &mut Model) -> Vec<Effect> {
    let rows = if m.cards.shared().away() {
        Vec::new()
    } else {
        m.readings.rows()
    };
    let readings = &m.readings;
    let outs = m.cards.settled(|k| readings.card(k));
    let opened = m
        .opening
        .key()
        .and_then(|k| rows.iter().find(|r| r.waiting().key() == k))
        .map(|r| (r.setup(), field(*r)));
    let mut effects = card::effects(outs, Ask::Card).0;
    match (&m.opening, opened) {
        (Opening::Pending(k), Some((setup, field))) => {
            if setup {
                m.folds.set(Group::Setup, Fold::Open).ok();
            }
            effects.push(Effect::Scroll {
                to: viewtree::Scroll::Into { field },
            });
            m.opening = Opening::Scrolled(k.clone());
        }
        (Opening::Pending(_) | Opening::Scrolled(_) | Opening::None, _) => {}
    }
    effects
}

fn open_names(m: &Model) -> Vec<String> {
    let mut names = m.folds.open_names();
    names.extend(m.cards.open_names());
    names
}

fn folded(m: &mut Model) -> Vec<Effect> {
    let names = open_names(m);
    m.restore.opened(names)
}

fn restored(m: &mut Model, restoring: Option<Restoring>) -> Vec<Effect> {
    let Some(restoring) = restoring else {
        return folded(m);
    };
    m.folds.open_named(restoring.open()).ok();
    m.cards.open_named(restoring.open());
    let mut effects = folded(m);
    effects.extend(restore::effects(Some(restoring)));
    effects
}

fn placed(m: &mut Model) -> Vec<Effect> {
    match (&m.opening, drawn(m)) {
        (Opening::None, Reply::Answered(_)) => {
            let restoring = m.restore.drawn();
            restored(m, restoring)
        }
        (Opening::Pending(_) | Opening::Scrolled(_), Reply::Answered(_)) => {
            m.restore.abandon();
            Vec::new()
        }
        (_, Reply::Asking) => Vec::new(),
    }
}

fn field(r: Row<'_>) -> String {
    match r {
        Row::Card(_, c, drawn) => format!("card/{}", card::Key::of(c.id, &drawn.row).print()),
        Row::Unresolved(w) => format!("decision/{}", w.key()),
    }
}

fn out(outs: Vec<card::Out>) -> Vec<Effect> {
    let (mut effects, replies) = card::effects(outs, Ask::Card);
    effects.extend(replies.into_iter().map(|k| Effect::Go {
        href: Place::Ask(&k.reference()).href(),
    }));
    effects
}

fn waiting_sentence(work: usize, steps: usize) -> String {
    let setup = chrome::counted(steps, "setup step", "setup steps");
    match (work, steps) {
        (0, 0) => String::new(),
        (w, 0) => format!("{} waiting on you.", chrome::counted(w, "thing", "things")),
        (0, _) => format!("{setup} waiting on you."),
        (w, _) => format!("{w} waiting on you, and {setup}."),
    }
}

fn row(m: &Model, shown: Row<'_>) -> Node<Msg> {
    let waits = shown.waiting();
    let opened = m.opening.key() == Some(waits.key());
    match shown {
        Row::Card(_, conversation, card) => {
            let proposal = &card.row;
            let placed = if card::is_setup(&proposal.card.by) {
                Placed::Setup
            } else {
                Placed::Inbox(conversation.title)
            };
            let drawn = Drawn {
                conversation: conversation.id,
                row: proposal,
                placed,
                reach: &m.context.reach,
                offsets: &m.context.offsets,
                names: m.known.names(None),
                opened,
            };
            m.cards.view(drawn, Vec::new(), Msg::Card)
        }
        Row::Unresolved(w) => {
            let said: Vec<Node<Msg>> = match w {
                Waiting::Proposal(p) => vec![
                    para("proposalbody", p.headline.as_str()),
                    para("proposalwhy", p.why.as_str()),
                ],
                Waiting::Decision(_, e) => match &e.authored {
                    None => vec![para("proposalbody", e.todo.as_str())],
                    Some(a) => vec![
                        Some(chrome::rich(
                            a.rich.body.drawn().map(|(_, html)| html),
                            &a.body,
                            "proposalbody",
                        )),
                        (!a.rationale.is_empty()).then(|| {
                            chrome::rich(
                                a.rich.rationale.drawn().map(|(_, html)| html),
                                &a.rationale.join(" "),
                                "proposalwhy",
                            )
                        }),
                    ]
                    .into_iter()
                    .flatten()
                    .collect(),
                },
            };
            let class = if opened {
                "batch decision-unresolved opened"
            } else {
                "batch decision-unresolved"
            };
            view! { Section {Class => class, Data("decision") => w.key(), Data("field") => format!("decision/{}", w.key())} [
                said,
                para("problem", m.readings.problem(w)),
            ] }
        }
    }
}

fn setup_row(m: &Model, rows: &[Row<'_>]) -> Option<Node<Msg>> {
    (!rows.is_empty()).then(|| {
        let n = rows.len();
        let label = format!(
            "Setup · {}",
            chrome::counted(n, "thing to set up", "things to set up")
        );
        let kids = rows
            .iter()
            .map(|r| (field(*r), row(m, *r)))
            .chain(std::iter::once((
                "settings".to_owned(),
                link(
                    "setupsettings",
                    Place::Settings(Section::Top),
                    "Open Settings",
                ),
            )))
            .collect::<Vec<_>>();
        let open = m.folds.of(&Group::Setup, Fold::Shut);
        let group = Disclosure::new(label, open, "setupbody").drawn(
            "",
            Msg::Fold(Group::Setup, open.flip()),
            || vec![view! { Div "setupbody" => kids }],
        );
        view! { Div "setupgroup" {Data("setup") => n.to_string()} [group] }
    })
}

fn unplaced_section(lines: &[(&str, &UnplacedProposal)]) -> Option<Node<Msg>> {
    (!lines.is_empty()).then(|| {
        view! { Div "unplaced" [lines.iter().map(|(conversation, u)| {
            let line = format!("proposal:{conversation}/{}", u.index);
            view! { Div "problem" {Data("unplaced") => &line} [
                para("", format!("No card for {line}: {}.", unheld(u.why))),
                link("", Place::conversation(conversation), "Open its conversation"),
            ] }
        }).collect::<Vec<_>>()] }
    })
}

fn unreadable_section(ws: &[Waiting<'_>]) -> Option<Node<Msg>> {
    (!ws.is_empty()).then(|| {
        view! { Div "unreadable" [ws.iter().map(|w| {
            let why = match w.standing() {
                Standing::Unreadable(why) => why,
                Standing::Open | Standing::Settled(..) => "",
            };
            view! { Div "problem" {Data("unreadable") => w.key()} [
                para("", format!("Cannot be read, so nothing acts on it: {why}.")),
                para("settledwhy", w.asked()),
            ] }
        }).collect::<Vec<_>>()] }
    })
}

#[derive(Debug, Clone, Copy)]
enum Spot {
    Open,
    Pile(pile::Way),
}

/// Decided without the rows, which may still hold an answered card open.
fn spot(state: ProposalState, stance: Stance<'_>) -> Spot {
    match state {
        ProposalState::Standing
        | ProposalState::Failed
        | ProposalState::Refused
        | ProposalState::Unfinished => {}
        ProposalState::Started | ProposalState::Unknown | ProposalState::Unreadable => {
            return Spot::Open;
        }
        ProposalState::Sent
        | ProposalState::Applied
        | ProposalState::Acted
        | ProposalState::Looked
        | ProposalState::Checked
        | ProposalState::Dismissed
        | ProposalState::Superseded
        | ProposalState::Withdrawn
        | ProposalState::DoneElsewhere => return Spot::Pile(pile::Way::Going),
    }
    let stands = match stance {
        Stance::Held { since } => Stands::Held {
            at: since.cast_signed(),
        },
        Stance::Going => Stands::Unsettled(held::Standing::Sending),
        Stance::Undecided | Stance::Waits | Stance::Unkept(_) | Stance::Refused(_) => {
            return Spot::Open;
        }
    };
    match pile::Placed::of(stands) {
        pile::Placed::Pile(way) => Spot::Pile(way),
        pile::Placed::Back(_) => Spot::Open,
    }
}

fn kept_item(w: Waiting<'_>, key: card::Key, way: pile::Way) -> Item<Msg> {
    let undo = match way {
        pile::Way::Held { .. } => pile::Undo::Sends(Msg::Card(key, card::Ev::LetGo)),
        pile::Way::Going | pile::Way::Done { .. } => pile::Undo::Closed,
    };
    Item {
        key: w.key().to_owned(),
        title: w.asked(),
        said: "Answered",
        source: Some(w.source()),
        way,
        undo,
    }
}

/// Today's settled decisions and the answered cards the rows still hold, in one pile.
fn settled_section(
    m: &Model,
    kept: Vec<Item<Msg>>,
    settled: &[(Waiting<'_>, &'static str, &str)],
) -> Option<Node<Msg>> {
    let taken = settled.iter().filter_map(|(w, how, at)| {
        Some(Item {
            key: w.key().to_owned(),
            title: w.asked(),
            said: how,
            source: Some(w.source()),
            way: pile::Way::Done { at: zone::ms(at)? },
            // A card answered here comes to stand among these.
            undo: pile::Undo::Closed,
        })
    });
    let mut items: Vec<Item<Msg>> = kept.into_iter().chain(taken).collect();
    items.sort_by_key(|i| i.way.rank());
    let open = m.folds.of(&Group::Settled, Fold::Shut);
    pile::drawn(
        &m.context.offsets,
        &items,
        ("decision", "decisions"),
        open,
        Msg::Fold(Group::Settled, open.flip()),
    )
}

impl Shares for Inbox {
    fn shared(m: &mut Model) -> &mut Shared {
        m.cards.shared_mut()
    }

    fn unheard(m: &Model) -> &Shared {
        m.cards.shared()
    }

    fn heard(m: &mut Model, spoken: crate::shared::Heard) -> Vec<Effect> {
        m.cards.shared_mut().heard(spoken);
        listed(m)
    }
}
