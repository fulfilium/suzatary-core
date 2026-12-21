//! The desk as an application, driven as `web/src/shell/tiles.ts` drives it: the host performs
//! each `Navigate` the desk answers by moving its address, and tells the desk the address moved.

use proptest::prelude::*;
use suzatary_pages::desk::{Desk, Dock, Model, Msg, Origin, Said};
use tiles::{Px, Share, Viewport};
use viewtree::{Navigate, Program, Requested};

use super::route::{hash, link, viewport};

/// The host's acts on the desk, each answered as the host answers it.
pub(crate) trait Host {
    /// The address moved to `url`.
    fn go(&mut self, url: &str);
    /// A link to `href` followed in the tile `key`.
    fn open(&mut self, key: u32, href: &str);
    fn dock(&mut self, dock: Dock);
    fn resize(&mut self, before: u32, after: u32, shares: [Share; 2]);
    fn room(&mut self, at: Viewport);
}

impl Host for Model {
    fn go(&mut self, url: &str) {
        let mut at = url.to_owned();
        let moved = Desk::update(self, Msg::Changed(at.clone()));
        performed(self, &mut at, moved);
    }

    fn open(&mut self, key: u32, href: &str) {
        let mut at = self.address();
        let asked = Desk::update(self, push(Origin::Tile { key: key.into() }, href));
        performed(self, &mut at, asked);
    }

    fn dock(&mut self, dock: Dock) {
        said(self, Said::Dock { dock });
    }

    fn resize(&mut self, before: u32, after: u32, shares: [Share; 2]) {
        let shares = shares.map(|s| u32::from(s.weight()));
        said(
            self,
            Said::Resize {
                before: before.into(),
                after: after.into(),
                shares,
            },
        );
    }

    fn room(&mut self, at: Viewport) {
        said(
            self,
            Said::Room {
                w: at.w.0,
                h: at.h.0,
            },
        );
    }
}

fn said(desk: &mut Model, s: Said) {
    assert!(
        Desk::update(desk, Msg::Said(s)).is_empty(),
        "what the host says moves no address"
    );
}

fn push(from: Origin, href: &str) -> Msg {
    Msg::Requested(Requested {
        from,
        to: Navigate::Push {
            url: href.to_owned(),
        },
    })
}

/// Each move the desk asked for, made at the host's address `at` and told back to the desk, as
/// the host does, until the desk asks for none.
fn performed(desk: &mut Model, at: &mut String, moves: Vec<Navigate<String>>) {
    for m in moves {
        let (Navigate::Push { url } | Navigate::Replace { url }) = m;
        at.clone_from(&url);
        let again = Desk::update(desk, Msg::Changed(url));
        performed(desk, at, again);
    }
}

/// A host's step: an address typed or moved to, or a link followed in a drawn tile (`Some`) or
/// outside every tile, as a new entry or in place.
#[derive(Debug, Clone)]
enum Step {
    Moved(String),
    Asked(Option<prop::sample::Index>, String, bool),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        hash().prop_map(Step::Moved),
        (
            proptest::option::of(any::<prop::sample::Index>()),
            link(),
            any::<bool>()
        )
            .prop_map(|(at, h, push)| Step::Asked(at, h, push)),
    ]
}

/// The pages of each workspace, in order.
fn workspaces(
    t: &tiles::Tiles<suzatary_pages::route::Route>,
) -> Vec<Vec<suzatary_pages::route::Route>> {
    t.root()
        .parts()
        .map(|p| {
            p.tree
                .leaves()
                .into_iter()
                .map(|l| l.page().clone())
                .collect()
        })
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// A request changes nothing: the desk answers one move and draws and prints what it did before.
    /// A request to replace is answered in place. One to push is answered as a new entry exactly
    /// where something new comes into view (`tiles::entry`), and Back and Forward then read each
    /// workspace as it was. Only that move, told back as a move of the address, changes the tree;
    /// and after every step the desk's address is the host's, so every address the host holds
    /// reached the desk, the desk's own pushes included.
    #[test]
    fn a_request_moves_the_address_only_by_its_answer(first in hash(), steps in prop::collection::vec(step(), 1..8), room in viewport()) {
        let mut desk = Model::new().expect("the destinations are a home");
        desk.room(room);
        let mut at = String::new();
        let moved = Desk::update(&mut desk, Msg::Changed(first.clone()));
        at.clone_from(&first);
        performed(&mut desk, &mut at, moved);
        prop_assert_eq!(desk.address(), at.clone());
        for s in steps {
            let mut asked = None;
            let m = suzatary_pages::desk::measures();
            let band = Viewport { w: room.w, h: room.h + m.row };
            let answered = match s {
                Step::Moved(to) => {
                    at.clone_from(&to);
                    Desk::update(&mut desk, Msg::Changed(to))
                }
                Step::Asked(tile, href, entry) => {
                    let from = tile.map_or(Origin::Outside, |i| {
                        let keys: Vec<u64> = desk.drawing(room).drawing.tiles.iter().map(|t| t.key).collect();
                        Origin::Tile { key: keys[i.index(keys.len())] }
                    });
                    let to = if entry { Navigate::Push { url: href } } else { Navigate::Replace { url: href } };
                    let (was, drawn, tiles) = (desk.address(), desk.drawing(room).drawing, desk.tiles().clone());
                    let answer = Desk::update(&mut desk, Msg::Requested(Requested { from, to: to.clone() }));
                    prop_assert_eq!(desk.address(), was.clone());
                    prop_assert_eq!(desk.drawing(room).drawing, drawn);
                    prop_assert_eq!(answer.len(), 1);
                    let pushed = matches!(answer[0], Navigate::Push { .. });
                    prop_assert!(entry || !pushed);
                    asked = entry.then_some((tiles, pushed, was));
                    answer
                }
            };
            performed(&mut desk, &mut at, answered);
            prop_assert_eq!(desk.address(), at.clone());
            if let Some((before, pushed, was)) = asked {
                prop_assert_eq!(pushed, tiles::entry(&before, desk.tiles(), band, &m) == tiles::Entry::Push);
                if pushed {
                    // Back reads the entry before, and Forward the entry after: every workspace as it was.
                    let now = desk.address();
                    let _ = Desk::update(&mut desk, Msg::Changed(was.clone()));
                    prop_assert_eq!(desk.address(), was);
                    prop_assert_eq!(workspaces(desk.tiles()), workspaces(&before));
                    let _ = Desk::update(&mut desk, Msg::Changed(now.clone()));
                    prop_assert_eq!(desk.address(), now);
                }
            }
        }
    }
}

#[test]
fn a_switch_of_workspace_leaves_what_was_opened_there_open() {
    let mut desk = Model::new().expect("the destinations are a home");
    desk.room(Viewport {
        w: Px(1440),
        h: Px(900),
    });
    desk.go("#/todo/a");
    let opened = workspaces(desk.tiles());
    assert_eq!(opened[0].len(), 2, "the list and the todo");
    let mut at = desk.address();
    for to in ["#/inbox", "#/"] {
        let moved = Desk::update(&mut desk, push(Origin::Outside, to));
        assert!(matches!(moved[..], [Navigate::Push { .. }]), "{to}");
        performed(&mut desk, &mut at, moved);
        assert_eq!(workspaces(desk.tiles()), opened, "{to}");
    }
    assert_eq!(desk.address(), "#/todo/a");
}
