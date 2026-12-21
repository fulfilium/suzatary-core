//! The desk under a host's runs of inputs, in any order: an address typed or a deep link, a link
//! tapped in a tile or outside every tile whose answer the host performs late (a tap during a
//! navigation), a destination gone to by its key, Back and Forward, a room that moves and the
//! secretary docked or let go. The host keeps a history as the browser does and tells the desk the
//! entry before the reader's before each move, as `web/src/shell/tiles.ts` does. After every input
//! the host and the desk agree on the address, the focused page's print parses back to it, a crumb
//! is Back only where Back lands on its page, and an entry gone back to focuses its page again.

use std::collections::BTreeMap;

use proptest::prelude::*;
use proptest::sample::Index;
use suzatary_pages::desk::{Desk, Dock, Model, Msg, Origin, Said};
use suzatary_pages::route::Route;
use tiles::Viewport;
use tileshost::Stands;
use viewtree::{Navigate, Program, Requested};

use super::route::{hash, link, viewport};

#[derive(Debug, Clone)]
enum Input {
    /// An address typed, or a link from outside the app (a bookmark, a notification).
    Typed(String),
    /// A link followed in a drawn tile (`Some`) or outside every tile, its answer kept to be
    /// performed later.
    Tapped(Option<Index>, String),
    /// The oldest answer kept, performed.
    Performed,
    /// A destination gone to by its key, as the keyboard pushes it.
    Keyed(Index),
    Back,
    Forward,
    Room(Viewport),
    /// The secretary held about a reference (`Some`) or let go.
    Docked(Option<String>),
}

fn input() -> impl Strategy<Value = Input> {
    let about = prop::sample::select(vec!["", "todo:life/a", "mail:m"]).prop_map(str::to_owned);
    prop_oneof![
        hash().prop_map(Input::Typed),
        (proptest::option::of(any::<Index>()), link()).prop_map(|(at, h)| Input::Tapped(at, h)),
        Just(Input::Performed),
        any::<Index>().prop_map(Input::Keyed),
        Just(Input::Back),
        Just(Input::Forward),
        viewport().prop_map(Input::Room),
        proptest::option::of(about).prop_map(Input::Docked),
    ]
}

/// The browser's history as the host writes it.
struct History {
    entries: Vec<String>,
    at: usize,
}

struct Run {
    desk: Model,
    history: History,
    room: Viewport,
    pending: Vec<Navigate<String>>,
    /// The focused page each address showed when it was the reader's.
    seen: BTreeMap<String, String>,
}

impl Run {
    fn new(first: &str, room: Viewport) -> Run {
        let mut run = Run {
            desk: Model::new().expect("the destinations are a home"),
            history: History {
                entries: vec![first.to_owned()],
                at: 0,
            },
            room,
            pending: Vec::new(),
            seen: BTreeMap::new(),
        };
        run.tell(Said::Room {
            w: room.w.0,
            h: room.h.0,
        });
        run.moved();
        run
    }

    fn tell(&mut self, s: Said) {
        assert!(Desk::update(&mut self.desk, Msg::Said(s)).is_empty());
    }

    /// The reader is at the history's current entry: the desk hears the entry before and the
    /// address, and its own moves are performed.
    fn moved(&mut self) {
        let behind = self
            .history
            .at
            .checked_sub(1)
            .map(|i| self.history.entries[i].clone());
        self.tell(Said::Behind { address: behind });
        let url = self.history.entries[self.history.at].clone();
        for m in Desk::update(&mut self.desk, Msg::Changed(url)) {
            self.perform(m);
        }
    }

    fn perform(&mut self, m: Navigate<String>) {
        match m {
            Navigate::Push { url } => {
                self.history.entries.truncate(self.history.at + 1);
                self.history.entries.push(url);
                self.history.at += 1;
            }
            Navigate::Replace { url } => self.history.entries[self.history.at] = url,
        }
        self.moved();
    }

    fn step(&mut self, i: Input) {
        match i {
            Input::Typed(url) => self.perform(Navigate::Push { url }),
            Input::Tapped(tile, href) => {
                let from = tile.map_or(Origin::Outside, |at| {
                    let keys: Vec<u64> = self
                        .desk
                        .drawing(self.room)
                        .drawing
                        .tiles
                        .iter()
                        .map(|t| t.key)
                        .collect();
                    Origin::Tile {
                        key: keys[at.index(keys.len())],
                    }
                });
                let to = Navigate::Push { url: href };
                let answer = Desk::update(&mut self.desk, Msg::Requested(Requested { from, to }));
                self.pending.extend(answer);
            }
            Input::Performed => {
                if !self.pending.is_empty() {
                    let m = self.pending.remove(0);
                    self.perform(m);
                }
            }
            Input::Keyed(at) => {
                let places = Route::destinations();
                let url = places[at.index(places.len())].href();
                self.perform(Navigate::Push { url });
            }
            Input::Back => {
                if self.history.at > 0 {
                    self.history.at -= 1;
                    self.moved();
                }
            }
            Input::Forward => {
                if self.history.at + 1 < self.history.entries.len() {
                    self.history.at += 1;
                    self.moved();
                }
            }
            Input::Room(at) => {
                self.room = at;
                self.tell(Said::Room {
                    w: at.w.0,
                    h: at.h.0,
                });
            }
            Input::Docked(about) => {
                let dock = about.map_or(Dock::Absent, |about| Dock::Held { about });
                self.tell(Said::Dock { dock });
            }
        }
    }

    fn check(&mut self) -> Result<(), TestCaseError> {
        let address = self.history.entries[self.history.at].clone();
        prop_assert_eq!(
            self.desk.address(),
            address.clone(),
            "the host and the desk hold one address"
        );
        let here = self.desk.tiles().focused().page().href();
        prop_assert_eq!(
            Route::parse(&here).href(),
            here.clone(),
            "the focused page's print parses back"
        );
        let behind = self.history.at.checked_sub(1).map(|i| {
            let mut cold = Model::new().expect("the destinations are a home");
            let _ = Desk::update(&mut cold, Msg::Changed(self.history.entries[i].clone()));
            Route::parse(&cold.tiles().focused().page().page()).href()
        });
        let d = self.desk.drawing(self.room).drawing;
        for c in d
            .rows
            .iter()
            .flat_map(|r| &r.crumbs)
            .filter(|c| c.at == Stands::Back)
        {
            prop_assert!(
                behind.as_ref().is_none_or(|b| b == c.leaf.href()),
                "Back lands on {} where {:?} is behind",
                c.leaf.href().to_owned(),
                behind
            );
        }
        if let Some(was) = self.seen.get(&address) {
            prop_assert_eq!(was, &here, "an entry gone back to focuses its page again");
        }
        self.seen.insert(address, here);
        Ok(())
    }
}

proptest! {
    #[test]
    fn the_desk_and_its_host_agree_under_any_run_of_inputs(first in hash(), room in viewport(), inputs in prop::collection::vec(input(), 1..14)) {
        let mut run = Run::new(&first, room);
        run.check()?;
        for i in inputs {
            run.step(i);
            run.check()?;
        }
    }
}
