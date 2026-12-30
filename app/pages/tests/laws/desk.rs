//! The desk as an application, driven as `web/src/shell/tiles.ts` drives it: the host performs
//! each `Navigate` the desk answers by moving its address, and tells the desk the address moved.

use proptest::prelude::*;
use suzatary_pages::desk::{Desk, Dock, Model, Msg, Origin, Said};
use suzatary_pages::route::Route;
use tiles::{Px, Viewport};
use tileshost::{Dressed, Pinned, Pull};
use viewtree::{Navigate, Program, Requested};

use super::route::{hash, link, viewport};

/// The host's acts on the desk, each answered as the host answers it.
pub(crate) trait Host {
    /// The address moved to `url`.
    fn go(&mut self, url: &str);
    /// A link to `href` followed in the tile `key`.
    fn open(&mut self, key: u32, href: &str);
    fn dock(&mut self, dock: Dock);
    fn pull(&mut self, before: u32, after: u32, by: Pull);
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

    fn pull(&mut self, before: u32, after: u32, by: Pull) {
        let line = (before.into(), after.into());
        assert!(
            Desk::update(self, Msg::Pull { line, by }).is_empty(),
            "a line pulled moves no address"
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
fn workspaces(t: &tiles::Tiles<Route>) -> Vec<Vec<Route>> {
    t.root()
        .iter()
        .map(|p| p.leaves().into_iter().map(|l| l.page().clone()).collect())
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// A request answers one move, and the desk keeps the tree it acted on, whose print is the
    /// move's address.
    /// A request to replace is answered in place. One to push is answered as a new entry exactly
    /// where something new comes into view (`tiles::entry`), and Back and Forward then read each
    /// workspace as it was. That move, told back as a move of the address, changes nothing drawn;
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
            let mut kept = None;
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
                    let (was, tiles) = (desk.address(), desk.tiles().clone());
                    let answer = Desk::update(&mut desk, Msg::Requested(Requested { from, to: to.clone() }));
                    prop_assert_eq!(answer.len(), 1);
                    let (Navigate::Push { url } | Navigate::Replace { url }) = &answer[0];
                    prop_assert_eq!(&desk.address(), url);
                    kept = Some(desk.drawing(room).drawing);
                    let pushed = matches!(answer[0], Navigate::Push { .. });
                    prop_assert!(entry || !pushed);
                    asked = entry.then_some((tiles, pushed, was));
                    answer
                }
            };
            performed(&mut desk, &mut at, answered);
            prop_assert_eq!(desk.address(), at.clone());
            if let Some(kept) = kept {
                prop_assert_eq!(desk.drawing(room).drawing, kept);
            }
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

/// What the person has open in each tab: `workspaces` without the secretary beside a page, which
/// follows the tab in focus.
fn paths(desk: &Model) -> Vec<Vec<Route>> {
    let mut paths = workspaces(desk.tiles());
    for path in &mut paths {
        path.retain(|p| !matches!(p, Route::Aside { .. }));
    }
    paths
}

/// The address the desk stands at once `to` was pressed.
fn pressed(desk: &mut Model, from: Origin, to: &str) -> String {
    let mut at = desk.address();
    let moved = Desk::update(desk, push(from, to));
    performed(desk, &mut at, moved);
    at
}

/// A person's move: a link followed in a drawn tile or from the palette, or a press on a tab, which
/// is what a tab's own page is from the palette too, or a press on a crumb.
#[derive(Debug, Clone)]
enum Press {
    Link(Option<prop::sample::Index>, String),
    Crumb(prop::sample::Index),
    Tab(prop::sample::Index),
}

fn press() -> impl Strategy<Value = Press> {
    prop_oneof![
        3 => (proptest::option::of(any::<prop::sample::Index>()), link())
            .prop_filter("a link names a page, no tree and no tab from outside", |(at, to)| {
                !to.contains('~') && (at.is_some() || !Route::destinations().contains(&Route::parse(to)))
            })
            .prop_map(|(at, to)| Press::Link(at, to)),
        1 => any::<prop::sample::Index>().prop_map(Press::Tab),
        1 => any::<prop::sample::Index>().prop_map(Press::Crumb),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// The tabs are the destinations in every state, one of them lit. A link lights no other tab and
    /// moves no other tab's path; a crumb moves no path at all. A press on another tab lights it and moves no path, and the press
    /// back is the state before both; a press on the lit tab leaves its own page there alone.
    #[test]
    fn a_link_stays_in_its_tab_and_a_tab_keeps_its_path(steps in prop::collection::vec(press(), 1..8), room in viewport()) {
        let tabs = Route::destinations();
        let mut desk = Model::new().expect("the destinations are a home");
        desk.room(room);
        for s in steps {
            let (was, before, lit) = (desk.address(), paths(&desk), desk.tiles().root().index());
            let mut expected = before.clone();
            let stands = match s {
                Press::Link(tile, to) => {
                    let from = tile.map_or(Origin::Outside, |i| {
                        let tiles = desk.drawing(room).drawing.tiles;
                        Origin::Tile { key: tiles[i.index(tiles.len())].key }
                    });
                    pressed(&mut desk, from, &to);
                    prop_assert_eq!(desk.tiles().focused().page(), &Route::parse(&to));
                    expected[lit] = paths(&desk).swap_remove(lit);
                    lit
                }
                Press::Crumb(i) => {
                    let rows = desk.drawing(room).drawing.rows;
                    let crumbs: Vec<_> = rows.into_iter().flat_map(|r| r.crumbs).collect();
                    if !crumbs.is_empty() {
                        let crumb = &crumbs[i.index(crumbs.len())];
                        pressed(&mut desk, Origin::Outside, &crumb.to);
                        prop_assert_eq!(&desk.tiles().focused().page().leaf(), &crumb.leaf);
                    }
                    lit
                }
                Press::Tab(i) => {
                    let i = i.index(tabs.len());
                    let there = pressed(&mut desk, Origin::Outside, &tabs[i].href());
                    if i == lit {
                        expected[lit] = vec![tabs[lit].clone()];
                    } else {
                        prop_assert_eq!(pressed(&mut desk, Origin::Outside, &tabs[lit].href()), was);
                        prop_assert_eq!(pressed(&mut desk, Origin::Outside, &tabs[i].href()), there);
                    }
                    i
                }
            };
            prop_assert_eq!(paths(&desk), expected);
            let bar = &serde_json::to_value(desk.drawing(room)).expect("a drawing is JSON")["bar"];
            let drawn: Vec<_> = ["shown", "more"].iter().flat_map(|k| bar[k].as_array().expect("tabs")).map(|t| (t["href"].clone(), t["active"].clone())).collect();
            let named: Vec<_> = tabs.iter().enumerate().map(|(i, r)| (r.href().into(), (i == stands).into())).collect();
            prop_assert_eq!(drawn, named);
        }
        // From wherever they ended, the way back goes to the page it names, and comes to an end.
        for _ in 0..32 {
            let back = &serde_json::to_value(desk.drawing(room)).expect("a drawing is JSON")["back"];
            let Some(to) = back["to"].as_str() else { return Ok(()) };
            pressed(&mut desk, Origin::Outside, to);
            let here = serde_json::to_value(desk.tiles().focused().page().leaf()).expect("a leaf is JSON");
            prop_assert_eq!(&here["label"], &back["label"]);
        }
        prop_assert!(false, "the way back does not end: {}", desk.address());
    }

    /// A talk alone on the screen is left for the page it covers.
    #[test]
    fn a_talk_alone_goes_back_to_the_page_it_covers(page in link(), about in "[a-z]{1,8}", w in 200u32..400) {
        prop_assume!(!page.contains("aside"));
        let room = Viewport { w: Px(w), h: Px(844) };
        let mut desk = Model::new().expect("the destinations are a home");
        desk.room(room);
        desk.go(&page);
        let covered = desk.address();
        pressed(&mut desk, Origin::Outside, &format!("#/aside/{about}"));
        let drawn = desk.drawing(room);
        prop_assert!(matches!(drawn.drawing.pinned, Pinned::Drawn { .. }), "{:?}", drawn.drawing.pinned);
        prop_assert_eq!(drawn.drawing.tiles.len(), 1);
        let back = &serde_json::to_value(&drawn).expect("a drawing is JSON")["back"];
        prop_assert_eq!((back["to"].as_str(), back["by"].as_str()), (Some(covered.as_str()), Some("Behind")));
    }
}
