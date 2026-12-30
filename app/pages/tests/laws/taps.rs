//! What a card asks once it was tapped, however the devices, the box and the network go on.

use std::collections::{BTreeMap, BTreeSet};

use prosopon::kept::{Line, Name, Root, Thing};
use prosopon_store::server::Says;
use suzatary_inbox::secretary::responded::{Done, Responded};
use suzatary_pages::shared::{Msg, Sharing};
use suzatary_taps::drawn::{self, Asked};
use viewtree::dom::Seen;
use viewtree::live::{Heard, Spoken};
use viewtree::program::Program as _;

use crate::cards::*;
use crate::common::*;
use crate::inbox::{answered, chains_read, drawn_with, host, rows_of, secret_card};

const CARDS: [&str; 2] = ["p0", "p1"];

/// Where the page is open: the phone and the laptop of one person.
const DEVICES: usize = 2;

/// One thing that happens to the pages, their devices or the box. `on` is a device, and `card` a card.
#[derive(Debug, Clone, Copy)]
enum Step {
    /// The person taps the card, if it asks.
    Taps { on: usize, card: usize },
    /// The device keeps what the page gave it.
    Keeps { on: usize },
    /// The time to undo is over.
    Lapses { on: usize },
    /// The box takes the taps that went out to it. The page does not hear so: that is [`Step::Hears`].
    Sends { on: usize },
    /// The box does not take them, as from a device that it does not trust.
    Refuses { on: usize },
    /// The box tried the card, and nothing was sent.
    Fails { card: usize },
    /// The box did what the card says.
    Acts { card: usize },
    /// The page and the box tell each other what they have.
    Hears { on: usize },
    /// The page reads the cards' rows as they are now.
    Reads { on: usize },
    /// The page is closed, and opened again.
    Reloads { on: usize },
    /// The host gives the page what it opened with once more: it does so each time that the box moves.
    Reopens { on: usize },
    /// The box makes a copy of what it has.
    Saves,
    /// The box lost what it has, and begins again with the last copy.
    Restores,
}

fn step() -> impl Strategy<Value = Step> {
    let on = 0..DEVICES;
    let card = 0..CARDS.len();
    prop_oneof![
        3 => (on.clone(), card.clone()).prop_map(|(on, card)| Step::Taps { on, card }),
        3 => on.clone().prop_map(|on| Step::Keeps { on }),
        3 => on.clone().prop_map(|on| Step::Lapses { on }),
        3 => on.clone().prop_map(|on| Step::Sends { on }),
        1 => on.clone().prop_map(|on| Step::Refuses { on }),
        2 => card.clone().prop_map(|card| Step::Fails { card }),
        1 => card.prop_map(|card| Step::Acts { card }),
        3 => on.clone().prop_map(|on| Step::Hears { on }),
        3 => on.clone().prop_map(|on| Step::Reads { on }),
        1 => on.clone().prop_map(|on| Step::Reloads { on }),
        1 => on.prop_map(|on| Step::Reopens { on }),
        1 => Just(Step::Saves),
        1 => Just(Step::Restores),
    ]
}

/// A card as its row says, by how far it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Row {
    Standing,
    Failed,
    Acted,
}

impl Row {
    const fn name(self) -> &'static str {
        match self {
            Row::Standing => "standing",
            Row::Failed => "failed",
            Row::Acted => "acted",
        }
    }
}

/// What the box has, and what a page heard of it.
#[derive(Clone)]
struct Known {
    inbox: Asked,
    rows: [Row; 2],
    /// The taps on each card.
    taps: [BTreeSet<Name>; 2],
    /// The taps that the box said no to.
    no: BTreeSet<Name>,
}

impl Known {
    /// Whether the card waits for a tap.
    fn asks(&self, card: usize) -> bool {
        self.rows[card] < Row::Acted && self.taps[card].is_subset(&self.no)
    }

    fn returned(&mut self, heard: &Self) {
        self.inbox.returned(&heard.inbox);
        self.no.extend(&heard.no);
        for card in 0..CARDS.len() {
            self.rows[card] = self.rows[card].max(heard.rows[card]);
            self.taps[card].extend(&heard.taps[card]);
        }
    }

    /// The box answers the taps that it has on `card`, if it did not close the card.
    fn answers(&mut self, card: usize, row: Row, answer: Responded) {
        if self.asks(card) || self.rows[card] == Row::Acted {
            return;
        }
        self.inbox.answers(CARDS[card], answer);
        self.rows[card] = row;
        if row == Row::Failed {
            self.no.extend(&self.taps[card]);
        }
    }
}

/// The person's last tap on a card of a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Last {
    None,
    /// It waits on the page for the objects that the card was drawn from.
    Waits,
    Made(Name),
}

struct Place {
    page: Runtime<Sharing<inbox::Inbox>>,
    /// What the page opened with.
    opening: Value,
    /// What the device keeps.
    kept: BTreeMap<Name, Root>,
    /// What the box told last.
    heard: Known,
    last: [Last; 2],
}

struct World {
    now: u64,
    places: [Place; DEVICES],
    host: Known,
    saved: Known,
}

fn key(card: usize) -> card::Key {
    card::Key {
        conversation: "s".to_owned(),
        index: u32::try_from(card).expect("a small number"),
    }
}

fn page(opening: &Value) -> Runtime<Sharing<inbox::Inbox>> {
    let (mut page, _) = Runtime::start(inbox::Flags {
        context: context(true),
        open: String::new(),
        now: 1_790_000_000_000,
    });
    let open = json!({"kind": "open"});
    let rows = rows_of([("s", 0, open.clone()), ("s", 1, open)]);
    let rows = answered(inbox::Hold::Rows(Watched::Proposals), &rows);
    for msg in chains_read(opening).into_iter().chain([rows]) {
        page.step(Msg::Page(msg));
    }
    page
}

impl Place {
    fn new(heard: &Known) -> Self {
        let opening = drawn::opened(&heard.inbox.told(), Vec::new());
        let mut place = Self {
            page: page(&opening),
            opening,
            kept: BTreeMap::new(),
            heard: heard.clone(),
            last: [Last::None; 2],
        };
        place.reads(heard);
        place
    }

    /// Whether the card takes a tap: its field is there, and it waits for nothing.
    fn asks(&self, card: usize) -> bool {
        let mut dom = viewtree::dom::Dom::default();
        let drawn = Sharing::<inbox::Inbox>::view(self.page.model());
        dom.apply(&viewtree::Painter::start(drawn).1);
        let page = dom.page();
        let Some(drawn) = inside(&page, "data-key", &format!("s/{card}")) else {
            return false;
        };
        let field = drawn_with(drawn, "data-field", &format!("secret/s/{card}"));
        field == 1 && drawn_with(drawn, "aria-label", "Waiting") == 0
    }

    /// The taps whose time to undo is over and that the box did not see.
    fn out(&self, host: &Known) -> Vec<Thing> {
        let taps = self.kept.values().filter(|root| root.rests.is_empty());
        let taps = taps.map(|root| root.thing.clone());
        taps.filter(|tap| !host.inbox.has(&tap.name())).collect()
    }

    fn device(&mut self, line: Line) {
        let heard = Heard::Took(Says::Device(line));
        self.page.step(Msg::Heard(Box::new(Spoken::Device(heard))));
    }

    fn taps(&mut self, card: usize, now: u64) {
        let filled = card::Ev::Entered(card::Entry::Filled);
        for msg in [
            inbox::Msg::Card(key(card), filled),
            inbox::Msg::Card(key(card), card::Ev::Yes(0)),
            host(sealing(key(card), CARDS[card]), &a_sealed_value()),
            host(moment(key(card), CARDS[card]), &json!(now)),
        ] {
            self.page.step(Msg::Page(msg));
        }
    }

    /// The tap on the card that the page gives its device to hold.
    fn held(&self, card: usize) -> Option<Name> {
        let on = on(card);
        let mut taps = holds(&self.page).into_iter().flat_map(|hold| hold.rests);
        let tap = taps.find(|tap| tap.text().is_ok_and(|tap| tap.contains(&on)))?;
        Some(tap.name())
    }

    fn keeps(&mut self) {
        for root in holds(&self.page) {
            let things = [vec![root.thing.clone()], root.rests.clone()].concat();
            self.kept.insert(root.thing.name(), root);
            self.device(Line::Took { things });
        }
    }

    fn lapses(&mut self) {
        let kept = std::mem::take(&mut self.kept);
        let (taps, holds): (Vec<Root>, Vec<Root>) =
            kept.into_values().partition(|root| root.rests.is_empty());
        let names = holds.iter().map(|hold| hold.thing.name()).collect();
        let out = holds.into_iter().flat_map(|hold| {
            let whose = hold.whose;
            let out = hold.rests.into_iter();
            out.map(move |tap| Root::of(whose, tap))
        });
        let taps = taps.into_iter().chain(out);
        self.kept = taps.map(|root| (root.thing.name(), root)).collect();
        self.device(Line::Gone { names });
    }

    /// A tap that waited on the page is made once the page has what its card was drawn from.
    fn makes(&mut self) {
        for card in 0..CARDS.len() {
            if self.last[card] == Last::Waits
                && let Some(tap) = self.held(card)
            {
                self.last[card] = Last::Made(tap);
            }
        }
    }

    fn hears(&mut self, host: &Known) {
        self.heard = host.clone();
        self.page.step(letter(&host.inbox.told()));
        self.makes();
    }

    fn reads(&mut self, host: &Known) {
        let rows = [0, 1].map(|card| {
            let mut row = secret_card(host.rows[card].name());
            row["index"] = json!(card);
            row["proposal"] = json!(CARDS[card]);
            row["over"] = json!(host.inbox.over(CARDS[card]));
            (row, None)
        });
        let cards = inbox::Hold::Rows(Watched::Cards("s".to_owned()));
        let read = answered(cards, &drawn_cards("s", &rows));
        self.page.step(Msg::Page(read));
        self.makes();
    }

    fn reloads(&mut self) {
        let roots = self.kept.values();
        let things: Vec<Thing> = roots
            .flat_map(|root| std::iter::once(&root.thing).chain(&root.rests))
            .cloned()
            .collect();
        for last in &mut self.last {
            // A tap that nobody kept went with the page.
            let stays = matches!(last, Last::Made(tap) if self.heard.inbox.has(tap)
                || things.iter().any(|thing| thing.name() == *tap));
            if !stays {
                *last = Last::None;
            }
        }
        self.opening = drawn::opened(&self.heard.inbox.told(), things);
        self.page = page(&self.opening);
    }

    fn reopens(&mut self) {
        let opening = inbox::Hold::Card(card::Held::Opening);
        self.page.step(Msg::Page(answered(opening, &self.opening)));
        self.makes();
    }
}

/// How a tap on the card is printed.
fn on(card: usize) -> String {
    format!("proposal='{}'", CARDS[card])
}

impl World {
    fn new() -> Self {
        let host = Known {
            inbox: Asked::of(&CARDS),
            rows: [Row::Standing; 2],
            taps: [BTreeSet::new(), BTreeSet::new()],
            no: BTreeSet::new(),
        };
        Self {
            now: 1_790_000_000_000,
            places: std::array::from_fn(|_| Place::new(&host)),
            saved: host.clone(),
            host,
        }
    }

    fn takes(&mut self, step: Step) {
        match step {
            Step::Taps { on, card } => {
                let place = &mut self.places[on];
                if !place.asks(card) {
                    return;
                }
                self.now += 1_000;
                place.taps(card, self.now);
                place.last[card] = Last::Waits;
                place.makes();
            }
            Step::Keeps { on } => self.places[on].keeps(),
            Step::Lapses { on } => self.places[on].lapses(),
            Step::Sends { on: from } => {
                self.host.returned(&self.places[from].heard);
                for tap in self.places[from].out(&self.host) {
                    let print = tap.text().expect("a print");
                    self.host.inbox.takes(print);
                    let card = [0, 1].into_iter().find(|card| print.contains(&on(*card)));
                    self.host.taps[card.expect("a tap on a card")].insert(tap.name());
                }
            }
            Step::Refuses { on } => {
                for tap in self.places[on].out(&self.host) {
                    let words = "This device may not answer.";
                    self.host.inbox.refuses(tap.name().to_hex(), words);
                    self.host.no.insert(tap.name());
                }
            }
            Step::Fails { card } => self.host.answers(card, Row::Failed, drawn::not_sent()),
            Step::Acts { card } => {
                let what = "It is stored.".to_owned();
                let done = Responded::Done(Done::Acted { what });
                self.host.answers(card, Row::Acted, done);
            }
            Step::Hears { on } => {
                self.host.returned(&self.places[on].heard);
                self.places[on].hears(&self.host);
            }
            Step::Reads { on } => self.places[on].reads(&self.host),
            Step::Reloads { on } => self.places[on].reloads(),
            Step::Reopens { on } => self.places[on].reopens(),
            Step::Saves => self.saved = self.host.clone(),
            Step::Restores => self.host = self.saved.clone(),
        }
    }
}

/// What stands in the first element that carries `name` as `value`.
fn inside<'a>(seen: &'a [Seen], name: &str, value: &str) -> Option<&'a [Seen]> {
    seen.iter().find_map(|seen| match seen {
        Seen::Element { attrs, kids, .. } => {
            if attrs.get(name).is_some_and(|is| is == value) {
                return Some(kids.as_slice());
            }
            inside(kids, name, value)
        }
        Seen::Text(_) | Seen::Foreign { .. } | Seen::Block { .. } => None,
    })
}

proptest! {
    /// Law: a card that was tapped on a device asks there again only once the box said no to the tap. When every device
    /// was heard, each asks what the box asks.
    #[test]
    fn a_tapped_card_never_waits_for_a_tap_again_unless_the_box_said_no(
        steps in proptest::collection::vec(step(), 0..40),
    ) {
        let mut world = World::new();
        let mut no: BTreeSet<Name> = BTreeSet::new();
        for step in steps {
            world.takes(step);
            no.extend(&world.host.no);
            for (on, place) in world.places.iter().enumerate() {
                for (card, name) in CARDS.iter().enumerate() {
                    let tapped = match place.last[card] {
                        Last::None => false,
                        Last::Waits => true,
                        Last::Made(tap) => !no.contains(&tap),
                    };
                    prop_assert!(!(tapped && place.asks(card)), "{step:?} made {} ask again on {on}", name);
                }
            }
        }
        for on in 0..DEVICES {
            for step in [
                Step::Hears { on },
                Step::Reads { on },
                Step::Keeps { on },
                Step::Lapses { on },
                Step::Sends { on },
            ] {
                world.takes(step);
            }
        }
        for on in 0..DEVICES {
            world.takes(Step::Hears { on });
            world.takes(Step::Reads { on });
            for (card, name) in CARDS.iter().enumerate() {
                let asks = world.host.asks(card);
                prop_assert_eq!(world.places[on].asks(card), asks, "{} at the end on {}", name, on);
            }
        }
    }
}

/// The row of a card can come before the objects that it was drawn from. A tap on it waits for them, and nothing else on
/// the page does.
#[test]
fn a_tap_on_a_card_drawn_ahead_of_the_inbox_waits_for_the_inbox() {
    let mut world = World::new();
    world.host.inbox.answers("p0", drawn::not_sent());
    world.host.rows[0] = Row::Failed;
    let [place, _] = &mut world.places;
    place.reads(&world.host);
    assert!(place.asks(0));

    place.taps(0, world.now + 1_000);
    assert!(!place.asks(0));
    assert_eq!(place.held(0), None);
    place.taps(1, world.now + 2_000);
    assert!(place.held(1).is_some());

    place.hears(&world.host);
    assert!(!place.asks(0));
    assert!(place.held(0).is_some());
}
