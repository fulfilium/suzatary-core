//! Home and the line under the windows: the applications with a few of their things, and what can be done with the page in
//! focus. It reads the app's own readings, and tells the desk what its pages are called.

use std::collections::BTreeMap;

use components::{
    Application, Can, Count, Fold, Keyboard, Listed, Offers, Panel, Pressed, Switch, Verb, home,
    offers,
};
use prodrome_json::FromJson;
use prosopon::{Never, Slot, read, watch};
use suzatary_base::reference::Reference;
use suzatary_conversations::secretary::store::Kind;
use suzatary_topics::wire::topics::{ConversationRow, ConversationsPayload, RowWords};
use tiles::Address;
use tileshost::{Front, Homes, Press as Pressing};
use ts_rs::TS;
use viewtree::Stroke::Char;
use viewtree::kit::Reading;
use viewtree::node::el;
use viewtree::{Node, Program, Tag};

use crate::actions::Actions;
use crate::chats::{latest, named, unopened};
use crate::chrome::counted;
use crate::desk::Index;
use crate::destination;
use crate::facts::Facts;
use crate::held::Folded;
use crate::keyed::LETTERS;
use crate::keys;
use crate::named::{Known, Named, once, words};
use crate::places::card_href;
use crate::route::{Page, Route};
use crate::runtime::{self, Context, Listening, Local};
use crate::strip::{Press, press};
use crate::subject;
use crate::todoparts::headline;
use crate::waiting::{CHAINS, Readings, Watched, open};
use crate::zone::{day_ms, ms};

/// The desktop as it stands. What the app itself offers depends on what this page reads, so the desk offers none of it.
type Beside = tileshost::Beside<Never>;

/// The secretary is asked about the page in focus where it is about one thing, else in their own conversation.
const ASK: Verb = Verb::new("Ask the secretary", &[Char('a')]);
/// The palette of the page in focus.
const SEARCH: Verb = Verb::new("Search", &[]);

/// How many of its things Home shows under an application.
const FEW: usize = 2;

#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "BarFlags")]
pub struct Flags {
    pub context: Context,
}

#[derive(Debug, Clone, PartialEq, PartialOrd, Ord, Eq)]
pub enum Hold {
    Rows(Watched),
    Subject(String),
    Desk,
    Shell,
    Fold,
    Talks,
    Letters,
}
viewtree::kinded!(Hold: Rows, Subject, Desk, Shell, Fold, Talks, Letters);

pub type Input = runtime::Input<Hold, Never>;
type Effect = runtime::Effect<Never>;

#[derive(Debug, Clone)]
pub enum Msg {
    Host(Box<Input>),
    Keys(Pressed<Msg>),
    Press(Press),
}

#[derive(Debug, Clone)]
pub struct Model {
    context: Context,
    keys: Keyboard,
    beside: Option<Beside>,
    facts: Option<Facts>,
    fold: Option<Folded>,
    /// The open chain's todos that wait on nothing, the most urgent first.
    todos: Vec<Listed>,
    /// Of every kind, for their names.
    talks: Option<Vec<ConversationRow>>,
    waiting: Readings,
    known: Known,
    /// What the desk was told.
    sent: Index,
}

impl Model {
    fn opened(&self) -> impl Iterator<Item = Page> + '_ {
        let homes = self.beside.iter().map(|beside| &beside.homes);
        let open = homes.flat_map(|homes| match homes {
            Homes::Alone => &[][..],
            Homes::Among { open, .. } => open,
        });
        open.map(|o| Route::parse(&o.page.href).page())
    }

    /// The first reading of the conversations pulls them all from the box, so the app's start never asks for it.
    fn reads_talks(&self) -> bool {
        let homes = self.beside.as_ref().map(|beside| &beside.homes);
        let home = matches!(
            homes,
            Some(Homes::Among {
                front: Front::Home,
                ..
            })
        );
        let [_, _, secretary, ..] = destination::all();
        home || self
            .opened()
            .any(|page| destination::of(&page) == secretary)
    }

    /// What an open page is about, or a talk is about.
    fn about(&self, page: &Page) -> Option<Reference> {
        if let Page::Talk { about } = page {
            return about.parse().ok();
        }
        subject::of(page, &self.facts.as_ref()?.chain)
    }

    fn orders(&mut self) {
        let (Some(fold), Some(facts)) = (&self.fold, &self.facts) else {
            return;
        };
        let Some(at) = ms(&fold.at) else { return };
        let today = day_ms(&self.context.offsets, at).to_string();
        let actions = Actions::of(fold, &facts.chain, &today);
        let past = actions.past.iter().map(|p| p.entry);
        let ordered = past.chain(actions.next.iter().map(|n| n.entry));
        let listed = ordered.map(|entry| Listed {
            name: headline(entry),
            href: Route::from(Page::Todo {
                id: entry.todo.clone(),
            })
            .href(),
        });
        self.todos = listed.collect();
    }

    fn name(&self, page: &Page) -> Option<String> {
        if let Page::Conversation { id } = page {
            let row = self.talks.iter().flatten().find(|row| row.id == *id)?;
            return title(row).map(str::to_owned);
        }
        let about = self.about(page)?;
        let held = self.known.names(None);
        if let Page::Talk { .. } = page {
            return Some(format!("About: {}", words(&about, held)));
        }
        match Named::of(&about, held) {
            Named::Titled { words, .. } => Some(words.to_owned()),
            Named::NotHeld { .. } => None,
        }
    }

    /// The conversations Home offers and the arrows walk, the latest first.
    fn topics(&self) -> Option<Vec<&ConversationRow>> {
        Some(latest(self.talks.as_ref()?, Kind::Topic))
    }

    fn index(&self) -> Index {
        let print = |listed: &Listed| Route::parse(&listed.href).page().print();
        let todos = self.todos.iter().map(|t| (print(t), t.name.clone()));
        let open = self.opened();
        let open = open.filter_map(|page| Some((page.print(), self.name(&page)?)));
        let talks = self.topics().into_iter().flatten();
        let talks = talks.map(|row| Page::Conversation { id: row.id.clone() }.print());
        Index {
            names: todos.chain(open).collect(),
            lists: BTreeMap::from([
                (Page::Todos.print(), self.todos.iter().map(print).collect()),
                (Page::Conversations.print(), talks.collect()),
            ]),
        }
    }

    /// Tells the desk what its pages are called, where that changed.
    fn tells(&mut self) -> Vec<Effect> {
        let index = self.index();
        if self.beside.is_none() || index == self.sent {
            return Vec::new();
        }
        self.sent = index.clone();
        press(Press::Knows { index })
    }

    fn held(&mut self, ask: Hold, reading: Reading<viewtree::Answer>) {
        match ask {
            Hold::Rows(w) => self.waiting.held(w, reading),
            Hold::Subject(of) => self.known.hear_subject(&of, reading),
            Hold::Desk => {
                if let Reading::Val { v } = read::<Option<Beside>>(reading) {
                    self.beside = v;
                }
            }
            Hold::Shell => {
                if let Reading::Val { v } = read::<Option<Facts>>(reading) {
                    self.facts = v;
                    self.orders();
                }
            }
            Hold::Fold => {
                if let Reading::Val { v } = read::<Option<Folded>>(reading) {
                    self.known.hear_fold(v.as_ref());
                    self.fold = v;
                    self.orders();
                }
            }
            Hold::Talks => {
                if let Reading::Val { v } = read::<ConversationsPayload>(reading) {
                    let mut talks = v.conversations;
                    talks.extend(unopened(&talks));
                    self.talks = Some(talks);
                }
            }
            Hold::Letters => {
                if let Some(letters) = keys::letters(reading)
                    && letters != self.keys.letters()
                {
                    self.keys = Keyboard::new(letters);
                }
            }
        }
    }

    fn todos(&self) -> Panel {
        let count = self.fold.as_ref().map(|_| self.todos.len());
        things(count, |n| format!("{n} open"), self.todos.iter().cloned())
    }

    fn asked(&self) -> Panel {
        let all = self.waiting.all();
        let mut asked: Vec<_> = open(&all).collect();
        asked.sort_by_key(|w| w.since());
        let count = self.waiting.read().then_some(asked.len());
        let asked = asked.iter().map(|w| Listed {
            name: w.asked(),
            href: card_href(w.key()),
        });
        things(count, |n| format!("{n} waiting"), asked)
    }

    fn talks(&self) -> Panel {
        let topics = self.topics();
        let count = topics.as_ref().map(Vec::len);
        let listed = topics.into_iter().flatten().filter_map(|row| {
            let id = row.id.clone();
            Some(Listed {
                name: title(row)?.to_owned(),
                href: Route::from(Page::Conversation { id }).href(),
            })
        });
        let said = |n| counted(n, "conversation", "conversations");
        things(count, said, listed)
    }

    fn applications(&self) -> Vec<Application> {
        let [todos, inbox, secretary, others @ ..] = destination::all();
        let listed = [
            (todos, self.todos()),
            (inbox, self.asked()),
            (secretary, self.talks()),
        ];
        let others = others.into_iter().map(|place| (place, Panel::None));
        let all = listed.into_iter().chain(others);
        all.map(|(place, panel)| place.application(panel)).collect()
    }

    /// What the app does with the page in focus, on every page.
    fn own(&self) -> Offers<Msg> {
        let search = offers![SEARCH => Can::now(Msg::Press(Press::Search))];
        // What a todo is about is not known before its chain is.
        let Some(facts) = &self.facts else {
            return search;
        };
        let at = &Route::parse(&facts.place).page();
        if matches!(at, Page::Conversation { .. } | Page::Talk { .. }) {
            return search;
        }
        let press = match subject::of(at, &facts.chain) {
            Some(about) => Pressing::Go {
                from: at.print(),
                to: Page::Talk {
                    about: about.to_string(),
                }
                .print(),
            },
            None => Pressing::Open {
                page: keys::ask().href(),
            },
        };
        offers![ASK => Can::now(Msg::Press(Press::Desktop { press }))].then(search)
    }
}

/// The first of an application's things, and how many there are where that is read.
fn things(
    count: Option<usize>,
    said: impl FnOnce(usize) -> String,
    all: impl Iterator<Item = Listed>,
) -> Panel {
    Panel::Things {
        count: Count {
            shown: count.map_or_else(String::new, |n| n.to_string()),
            said: count.map_or_else(String::new, said),
        },
        things: all.take(FEW).collect(),
    }
}

/// Where the device holds its words.
fn title(row: &ConversationRow) -> Option<&str> {
    match &row.words {
        RowWords::Read { title, .. } => Some(named(title)),
        RowWords::NotHere { .. } | RowWords::Unread {} => None,
    }
}

#[derive(Debug)]
pub enum Bar {}

impl Program for Bar {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = Flags;
    type Slot = Slot<Hold, Never>;
    type Sub = runtime::Sub;

    fn init(flags: Flags) -> (Model, Vec<Effect>) {
        let m = Model {
            context: flags.context,
            keys: Keyboard::new(Switch::Off),
            beside: None,
            facts: None,
            fold: None,
            todos: Vec::new(),
            talks: None,
            waiting: Readings::of(&CHAINS),
            known: Known::default(),
            sent: Index::default(),
        };
        (m, Vec::new())
    }

    crate::runtime::holds_input!();

    fn subscriptions(m: &Model) -> Listening<Hold, Never> {
        let about = m.opened().filter_map(|page| m.about(&page));
        let mail = once(about.filter(|r| !matches!(r, Reference::Todo(_))));
        m.waiting
            .listening(Hold::Rows)
            .chain([
                watch(Hold::Desk, Local::Desk),
                watch(Hold::Shell, Local::Shell),
                watch(Hold::Fold, Local::Fold),
                watch(
                    Hold::Letters,
                    Local::Kept {
                        key: LETTERS.to_owned(),
                    },
                ),
            ])
            .chain(
                m.reads_talks()
                    .then(|| watch(Hold::Talks, Local::Conversations)),
            )
            .chain(Known::listening(&mail, Hold::Fold, Hold::Subject))
            .collect()
    }

    fn update(m: &mut Model, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Host(input) => match *input {
                Input::Context(context) => {
                    m.context = context;
                    m.orders();
                    m.tells()
                }
                Input::Moved { .. } => Vec::new(),
                Input::Held { ask, reading, .. } => {
                    m.held(ask, reading);
                    m.tells()
                }
                Input::Answered { ask, .. }
                | Input::Kept { ask, .. }
                | Input::Changed { ask, .. }
                | Input::Heard { ask, .. }
                | Input::Opened { ask }
                | Input::Lost { ask } => match ask {},
            },
            Msg::Keys(pressed) => match m.keys.heard(pressed) {
                Some(msg) => Self::update(m, msg),
                None => Vec::new(),
            },
            Msg::Press(said) => press(said),
        }
    }

    fn view(m: &Model) -> Node<Msg> {
        let desktop = |press| Msg::Press(Press::Desktop { press });
        // There is nothing to say of windows before they stand.
        let Some(Beside { line, homes, .. }) = &m.beside else {
            return el(Tag::Div).node();
        };
        let keys = m.keys.over(line.offers(m.own(), desktop), Msg::Keys);
        let home = match homes {
            Homes::Alone => None,
            Homes::Among { open, front, .. } => {
                let over = match front {
                    Front::Windows => Fold::Shut,
                    Front::Home => Fold::Open,
                };
                let press = desktop(Pressing::Home);
                Some(home("Applications", &m.applications(), open, over, press))
            }
        };
        let bar = el(Tag::Div).child(line.line(&keys)).child(home);
        keys.hears(bar).node()
    }
}
