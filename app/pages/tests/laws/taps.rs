//! What a card asks once it was tapped, however the device, the box and the readings go on.

use std::collections::BTreeMap;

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

/// One thing that happens to the page, its device or the box. A number is a card.
#[derive(Debug, Clone, Copy)]
enum Step {
    /// The person taps the card, if it asks.
    Taps(usize),
    /// The device keeps what the page gave it.
    Keeps,
    /// The time to undo is over.
    Lapses,
    /// The box takes the taps that went out to it.
    Sends,
    /// The box does not take them.
    Refuses,
    /// The box tried the card, and nothing was sent.
    Fails(usize),
    /// The box did what the card says.
    Acts(usize),
    /// The page hears what the box has.
    Hears,
    /// The page reads the cards' rows as they are now.
    Reads,
    /// The page is closed, and opened again.
    Reloads,
}

fn step() -> impl Strategy<Value = Step> {
    let card = 0..CARDS.len();
    prop_oneof![
        3 => card.clone().prop_map(Step::Taps),
        3 => Just(Step::Keeps),
        3 => Just(Step::Lapses),
        3 => Just(Step::Sends),
        1 => Just(Step::Refuses),
        2 => card.clone().prop_map(Step::Fails),
        1 => card.prop_map(Step::Acts),
        3 => Just(Step::Hears),
        3 => Just(Step::Reads),
        1 => Just(Step::Reloads),
    ]
}

/// The person's last tap on a card.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Last {
    None,
    /// The box has not said no to it.
    Tapped(Name),
    No,
}

struct World {
    now: u64,
    page: Runtime<Sharing<inbox::Inbox>>,
    /// What the device keeps.
    kept: BTreeMap<Name, Root>,
    /// The taps that the box took or refused.
    sent: Vec<Name>,
    inbox: Asked,
    /// What the box told last.
    told: Value,
    last: [Last; 2],
    /// Each card as its row says.
    rows: [&'static str; 2],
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

impl World {
    fn new() -> Self {
        let inbox = Asked::of(&CARDS);
        let told = inbox.told();
        let mut world = Self {
            now: 1_790_000_000_000,
            page: page(&drawn::opened(&told, Vec::new())),
            kept: BTreeMap::new(),
            sent: Vec::new(),
            inbox,
            told,
            last: [Last::None, Last::None],
            rows: ["standing"; 2],
        };
        world.takes(Step::Reads);
        world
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
    fn out(&self) -> Vec<Thing> {
        let taps = self.kept.values().filter(|root| root.rests.is_empty());
        let taps = taps.map(|root| root.thing.clone());
        taps.filter(|tap| !self.sent.contains(&tap.name()))
            .collect()
    }

    /// The box says no to these taps.
    fn no(&mut self, taps: &[Name]) {
        for last in &mut self.last {
            if matches!(last, Last::Tapped(tap) if taps.contains(tap)) {
                *last = Last::No;
            }
        }
    }

    fn device(&mut self, line: Line) {
        let heard = Heard::Took(Says::Device(line));
        self.page.step(Msg::Heard(Box::new(Spoken::Device(heard))));
    }

    fn taps(&mut self, card: usize) {
        self.now += 1_000;
        let filled = card::Ev::Entered(card::Entry::Filled);
        for msg in [
            inbox::Msg::Card(key(card), filled),
            inbox::Msg::Card(key(card), card::Ev::Yes(0)),
            host(sealing(key(card), CARDS[card]), &a_sealed_value()),
            host(moment(key(card), CARDS[card]), &json!(self.now)),
        ] {
            self.page.step(Msg::Page(msg));
        }
    }

    /// The tap on the card that the page gives its device to hold.
    fn held(&self, card: usize) -> Option<Name> {
        let on = format!("proposal='{}'", CARDS[card]);
        let mut taps = holds(&self.page).into_iter().flat_map(|hold| hold.rests);
        let tap = taps.find(|tap| tap.text().is_ok_and(|tap| tap.contains(&on)))?;
        Some(tap.name())
    }

    fn takes(&mut self, step: Step) {
        match step {
            Step::Taps(card) if self.asks(card) => {
                self.taps(card);
                let tap = self.held(card).expect("the tap waits for its Undo");
                self.last[card] = Last::Tapped(tap);
            }
            Step::Taps(_) => {}
            Step::Keeps => {
                for root in holds(&self.page) {
                    let things = [vec![root.thing.clone()], root.rests.clone()].concat();
                    self.kept.insert(root.thing.name(), root);
                    self.device(Line::Took { things });
                }
            }
            Step::Lapses => {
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
            Step::Sends => {
                for tap in self.out() {
                    self.inbox.takes(tap.text().expect("a print"));
                    self.sent.push(tap.name());
                }
            }
            Step::Refuses => {
                let taps: Vec<Name> = self.out().iter().map(Thing::name).collect();
                for tap in &taps {
                    self.inbox
                        .refuses(tap.to_hex(), "This device may not answer.");
                }
                self.no(&taps);
                self.sent.extend(taps);
            }
            Step::Fails(card) => self.answers(card, "failed", drawn::not_sent()),
            Step::Acts(card) => {
                let what = "It is stored.".to_owned();
                self.answers(card, "acted", Responded::Done(Done::Acted { what }));
            }
            Step::Hears => {
                self.told = self.inbox.told();
                self.page.step(letter(&self.told));
            }
            Step::Reads => {
                let rows = [0, 1].map(|card| {
                    let mut row = secret_card(self.rows[card]);
                    row["index"] = json!(card);
                    row["proposal"] = json!(CARDS[card]);
                    row["over"] = json!(self.inbox.over(CARDS[card]));
                    (row, None)
                });
                let cards = inbox::Hold::Rows(Watched::Cards("s".to_owned()));
                let read = answered(cards, &drawn_cards("s", &rows));
                self.page.step(Msg::Page(read));
            }
            Step::Reloads => {
                let roots = self.kept.values();
                let things: Vec<Thing> = roots
                    .flat_map(|root| std::iter::once(&root.thing).chain(&root.rests))
                    .cloned()
                    .collect();
                for last in &mut self.last {
                    // A tap that nobody kept went with the page.
                    if let Last::Tapped(tap) = last
                        && !self.sent.contains(tap)
                        && !things.iter().any(|thing| thing.name() == *tap)
                    {
                        *last = Last::None;
                    }
                }
                self.page = page(&drawn::opened(&self.told, things));
            }
        }
    }

    /// The box answers the taps that it has on `card`, if it did not close the card.
    fn answers(&mut self, card: usize, row: &'static str, answer: Responded) {
        let Last::Tapped(tap) = self.last[card].clone() else {
            return;
        };
        if !self.sent.contains(&tap) || self.rows[card] == "acted" {
            return;
        }
        self.inbox.answers(CARDS[card], answer);
        self.rows[card] = row;
        if row == "failed" {
            self.no(&[tap]);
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
    /// Law: a card that was tapped asks again only once the box said no to the tap, and then it does ask again.
    #[test]
    fn a_tapped_card_never_waits_for_a_tap_again_unless_the_box_said_no(
        steps in proptest::collection::vec(step(), 0..40),
    ) {
        let mut world = World::new();
        for step in steps {
            world.takes(step);
            for card in 0..CARDS.len() {
                let tapped = matches!(world.last[card], Last::Tapped(_));
                prop_assert!(!(tapped && world.asks(card)), "{step:?} made {} ask again", CARDS[card]);
            }
        }
        for step in [Step::Keeps, Step::Lapses, Step::Sends, Step::Hears, Step::Reads] {
            world.takes(step);
        }
        for card in 0..CARDS.len() {
            let asks = !matches!(world.last[card], Last::Tapped(_));
            prop_assert_eq!(world.asks(card), asks, "{} at the end, {:?}", CARDS[card], world.last[card]);
        }
    }
}

/// The row of a card can come before the objects that it was drawn from. A tap on it waits for them, and nothing else on
/// the page does.
#[test]
fn a_tap_on_a_card_drawn_ahead_of_the_inbox_waits_for_the_inbox() {
    let mut world = World::new();
    world.inbox.answers("p0", drawn::not_sent());
    world.rows[0] = "failed";
    world.takes(Step::Reads);
    assert!(world.asks(0));

    world.taps(0);
    assert!(!world.asks(0));
    assert_eq!(world.held(0), None);
    world.takes(Step::Taps(1));
    assert!(world.held(1).is_some());

    world.takes(Step::Hears);
    assert!(!world.asks(0));
    assert!(world.held(0).is_some());
}
