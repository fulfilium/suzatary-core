//! The Inbox: what waits on the owner, ascending in urgency, then what was settled today. A row
//! this app cannot resolve is plain text with no control.

use crate::held;
use crate::pile::{self, Item, Stands};
use crate::waiting::Standing;
use prodrome_json::FromJson;
use suzatary_base::opaque::Opaque;
use suzatary_topics::wire::topics::UnplacedProposal;
use ts_rs::TS;
use viewtree::Attr::{Class, Data};
use viewtree::kit::{Reading, para};
use viewtree::node::slot;
use viewtree::{Node, Program, view};

use crate::card::{self, Cards, Drawn, Placed};
use crate::chrome::{self, Chrome, Masthead, Shape, Status, link};

use crate::named::Known;
use crate::places::Place;
use crate::restore::{self, Ends, Restore, Restoring};
use crate::runtime::{self, Context, Due, Listening};
use crate::settings::Section;
use crate::waiting::{CHAINS, Readings, Reply, Row, Waiting, Watched, unheld};
use crate::zone;
use components::{Disclosure, Fold, Folds};
use prosopon::{Slot, read, watch};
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
    Card(card::Key),
    Titles,
    Subject(String),
    /// The shelf of places this device keeps.
    Shelf,
    /// Where the box last rested.
    Rested,
}

viewtree::kinded!(Hold: Rows, Card, Titles, Subject, Shelf, Rested);

pub type Ask = card::Asking;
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
    today: chrono::NaiveDate,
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
    type Cause = Due;

    fn owes(effect: &Effect) -> Vec<Due> {
        if matches!(effect, Effect::Other(runtime::AppEffect::Undoable { .. })) {
            return vec![Due::Undo];
        }
        let mut due = runtime::owes(effect);
        if !due.is_empty() {
            due.push(Due::Standing);
            due.extend([
                Due::Verdict,
                Due::Posting,
                Due::Taken,
                Due::Waits,
                Due::Proposed,
            ]);
        }
        due
    }

    /// The reading of a conversation's cards carries the verdict on an answer, taken or refused,
    /// in the one frame.
    fn settles(msg: &Msg) -> Vec<Due> {
        let Msg::Host(input) = msg else {
            return Vec::new();
        };
        if let Input::Answered {
            ask: Ask::LetGo { .. },
            ..
        } = &**input
        {
            return vec![Due::Undo];
        }
        let Input::Held { ask, reading, .. } = &**input else {
            return Vec::new();
        };
        if matches!(ask, Hold::Rows(Watched::Cards(_))) {
            let mut due = crate::waiting::stages_in_cards(reading);
            if !due.contains(&Due::Refusal) {
                due.insert(Due::Landing);
            }
            due.into_iter().collect()
        } else if matches!(ask, Hold::Rows(Watched::Waiting)) {
            vec![Due::Waits]
        } else if matches!(ask, Hold::Rows(Watched::Proposals)) {
            vec![Due::Proposed]
        } else if matches!(ask, Hold::Card(_)) {
            vec![Due::Standing]
        } else {
            Vec::new()
        }
    }

    fn init(flags: Flags) -> (Model, Vec<Effect>) {
        let readings = Readings::of(&CHAINS);
        let today = zone::day_ms(&flags.context.offsets, flags.now);
        let model = Model {
            context: flags.context,
            readings,
            cards: Cards::default(),
            known: Known::default(),
            today,
            folds: Folds::new(),
            opening: if flags.open.is_empty() {
                Opening::None
            } else {
                Opening::Pending(flags.open)
            },
            restore: Restore::new("inbox".to_owned(), Ends::Top),
        };
        (model, Vec::new())
    }

    fn subscriptions(m: &Model) -> Listening<Hold, Ask> {
        let [places, resting] = Restore::watching();
        let rows = m.readings.rows();
        let sources = crate::named::once(rows.iter().flat_map(|r| match r {
            Row::Card(_, _, row) => row.sources.clone(),
            Row::Unresolved(_) => Vec::new(),
        }));
        let cards = card::listening(
            rows.iter().filter_map(|r| match r {
                Row::Card(_, c, row) => Some((c.id, *row)),
                Row::Unresolved(_) => None,
            }),
            Hold::Card,
        );
        m.readings
            .listening(Hold::Rows)
            .chain(cards)
            .chain(Known::listening(&sources, Hold::Titles, Hold::Subject))
            .chain([watch(Hold::Shelf, places), watch(Hold::Rested, resting)])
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
                        let mut effects = seen(m);
                        effects.extend(placed(m));
                        effects
                    }
                    Hold::Card(key) => {
                        if let Reading::Val { v } = read::<Opaque>(reading) {
                            m.cards.held(key, &v.0);
                        }
                        Vec::new()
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
                Input::Answered { ask, answer } => {
                    let readings = &m.readings;
                    let outs = m.cards.asked(ask, answer, |k| readings.card(k));
                    out(outs)
                }
                Input::Heard { ask, .. } | Input::Opened { ask } | Input::Lost { ask } => {
                    match ask {}
                }
            },
            Msg::Card(key, ev) => {
                let rows = m.readings.rows();
                match row_of(&rows, &key).cloned() {
                    Some(row) => {
                        let outs = m.cards.update(&key, &row, ev);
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
        // Nothing is drawn until every first card has arrived; after that a row waits for its card alone.
        let (state, waiting, status, listed) = match m.readings.reply() {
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
        ];
        chrome::page(chrome, status, body)
    }
}

/// The count of what waits, and every keyed child of the list, for rows whose cards have all arrived.
fn answered(m: &Model, rows: &[Row<'_>], whole: bool) -> (String, Vec<(String, Node<Msg>)>) {
    let (answered_rows, rows): (Vec<Row<'_>>, Vec<Row<'_>>) =
        rows.iter().copied().partition(|r| took(m, *r));
    let (work, setup): (Vec<Row<'_>>, Vec<Row<'_>>) = rows.iter().partition(|r| !r.setup());
    let unplaced = m.readings.unplaced();
    let owed = rows.len() + unplaced.len();
    let all = m.readings.all();
    let settled = crate::waiting::settled_on(&all, m.today, &m.context.offsets);
    let unreadable: Vec<Waiting<'_>> = all
        .iter()
        .copied()
        .filter(|w| matches!(w.standing(), Standing::Unreadable(_)))
        .collect();
    // Keyed by card, so a card's body arriving above another moves that card and never draws
    // it again: a secret's field holds its words in the DOM alone.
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
        ("settled", settled_section(m, &answered_rows, &settled)),
    ]
    .into_iter()
    .filter_map(|(k, n)| n.map(|n| (k.to_owned(), n)));
    (
        waiting_sentence(owed - setup.len(), setup.len()),
        listed.into_iter().chain(sections).collect(),
    )
}

fn took(m: &Model, row: Row<'_>) -> bool {
    match row {
        Row::Card(_, conversation, card) => m
            .cards
            .stance(&card::Key::of(conversation.id, card), card)
            .took(),
        Row::Unresolved(_) => false,
    }
}

fn row_of<'a>(
    rows: &[Row<'a>],
    key: &card::Key,
) -> Option<&'a suzatary_topics::wire::topics::ProposalRow> {
    rows.iter().find_map(|r| match r {
        Row::Card(_, c, row) if card::Key::of(c.id, row) == *key => Some(*row),
        Row::Card(..) | Row::Unresolved(_) => None,
    })
}

fn seen(m: &mut Model) -> Vec<Effect> {
    let rows = m.readings.rows();
    let readings = &m.readings;
    let outs = m.cards.settled(|k| readings.card(k));
    let opened = m
        .opening
        .key()
        .and_then(|k| rows.iter().find(|r| r.waiting().key() == k))
        .map(|r| (r.setup(), field(*r)));
    let mut effects = card::effects(outs, |a| a).0;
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

/// The folds that are open, as the shelf names them.
fn open_names(m: &Model) -> Vec<String> {
    let mut names = m.folds.open_names();
    names.extend(m.cards.open_names());
    names
}

/// The shelf follows the page's folds.
fn folded(m: &mut Model) -> Vec<Effect> {
    let names = open_names(m);
    m.restore.opened(names)
}

/// The box goes back where it was, and the folds open that were open.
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

/// The first draw that lists the rows is where the box goes back to, unless the page was opened to a row.
fn placed(m: &mut Model) -> Vec<Effect> {
    match (&m.opening, m.readings.reply()) {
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
        Row::Card(_, c, row) => format!("card/{}", card::Key::of(c.id, row).print()),
        Row::Unresolved(w) => format!("decision/{}", w.key()),
    }
}

fn out(outs: Vec<card::Out>) -> Vec<Effect> {
    let (mut effects, replies) = card::effects(outs, |a| a);
    // This page has no composer, so Reply opens the conversation with the card attached.
    effects.extend(replies.into_iter().map(|k| {
        Effect::Go {
            href: Place::Conversation {
                id: &k.conversation,
                reference: &k.reference(),
                focus: false,
                at: None,
            }
            .href(),
        }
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
    let unpriced = waits.unpriced().map(|chain| {
        para(
            "legend notyetpriced",
            format!(
                "Not yet priced: this device holds nothing of {} yet, so it is listed last.",
                crate::listname::said(chain)
            ),
        )
    });
    match shown {
        Row::Card(_, conversation, proposal) => {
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
            m.cards.view(drawn, unpriced, Vec::new(), Msg::Card)
        }
        Row::Unresolved(w) => {
            let said: Vec<Node<Msg>> = match w {
                Waiting::Proposal(p, _) => vec![
                    para("proposalbody", p.headline.as_str()),
                    para("proposalwhy", p.why.as_str()),
                ],
                Waiting::Decision(_, e) => match &e.authored {
                    None => vec![para("proposalbody", e.todo.as_str())],
                    Some(a) => vec![
                        Some(chrome::rich(
                            a.rich.body.as_deref(),
                            &a.body,
                            "proposalbody",
                        )),
                        (!a.rationale.is_empty()).then(|| {
                            chrome::rich(
                                a.rich.rationale.as_deref(),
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
                unpriced,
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
                link("", Place::Conversation { id: conversation, reference: &line, focus: false, at: None }, "Open its conversation"),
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

/// What the page knows of an answered card: held on the device, or on its way to the box. A card
/// the box has taken is in the settled list by its own state.
fn kept_stands(stance: &card::Stance<'_>, asks: bool) -> Option<Stands> {
    use suzatary_topics::wire::topics::CardStanding as S;
    match stance {
        card::Stance::Journal(S::Held { until }) => Some(Stands::Held { until: *until }),
        card::Stance::Made | card::Stance::Journal(S::Kept {}) => {
            Some(Stands::Unsettled(held::Standing::Kept {}))
        }
        card::Stance::Journal(S::Sending {}) => Some(Stands::Unsettled(held::Standing::Sending)),
        card::Stance::Journal(S::AwaitingTrust {}) => {
            Some(Stands::Unsettled(held::Standing::AwaitingTrust))
        }
        card::Stance::Journal(S::Taken {}) => {
            asks.then_some(Stands::Unsettled(held::Standing::Sending))
        }
        card::Stance::Undecided
        | card::Stance::Unkept(_)
        | card::Stance::Journal(S::Unmade {} | S::Refused { .. }) => None,
    }
}

/// Today's settled decisions, and the answers the device holds or has sent, in one pile.
fn settled_section(
    m: &Model,
    answered: &[Row<'_>],
    settled: &[(Waiting<'_>, &'static str, &str)],
) -> Option<Node<Msg>> {
    let kept = answered.iter().filter_map(|r| {
        let Row::Card(w, conversation, card) = *r else {
            return None;
        };
        let key = card::Key::of(conversation.id, card);
        let stands = kept_stands(&m.cards.stance(&key, card), card.state.asks())?;
        let way = match pile::Placed::of(stands) {
            pile::Placed::Pile(way) => way,
            pile::Placed::Back(_) => return None,
        };
        let act = match way {
            pile::Way::Held { .. } => Some(("Undo", Msg::Card(key, card::Ev::LetGo))),
            pile::Way::Going | pile::Way::Done { .. } => None,
        };
        Some(Item {
            key: w.key().to_owned(),
            title: w.asked(),
            said: "answered",
            source: Some(w.source()),
            way,
            act,
        })
    });
    let taken = settled.iter().filter_map(|(w, how, at)| {
        Some(Item {
            key: w.key().to_owned(),
            title: w.asked(),
            said: how,
            source: Some(w.source()),
            way: pile::Way::Done { at: zone::ms(at)? },
            act: None,
        })
    });
    let mut items: Vec<Item<Msg>> = kept.chain(taken).collect();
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
