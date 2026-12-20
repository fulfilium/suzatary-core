//! The app's one `viewtree::Application`: the bar's destinations are the root's workspaces and a
//! page's route is a leaf, arranged for the room and drawn by the host. The address is the tree's
//! print, bare where the tree is a workspace's home or a home with one page opened from it. The
//! secretary beside a page is the pinned leaf `Route::Aside`, held by the `Dock` (`dock::of`).

use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use tiles::{
    Act, Arranged, At, Axis, Entry, Fit, Home, Id, Leaf, Measures, Node, Page, Part, Pin, Policy,
    Px, Rect, RootRow, Share, Tiles, Tree, Unfit, Viewport,
};
use ts_rs::TS;
use viewtree::{Application, Navigate, Program, Requested};

use crate::destination::{self, Bar};
use crate::measure;
use crate::route::{Fold, Kind, Route};
use crate::runtime::Opens;
use prosopon::Never;

pub struct Desk;

#[derive(Clone)]
pub struct Model {
    tiles: Tiles<Route>,
    /// The shares set at dividers in this tab, each row a resize left, drawn on every node whose
    /// children are of its kinds. The address does not carry them.
    resized: Vec<Resized>,
    dock: Dock,
    room: Viewport,
    /// The focused page of the history's entry before the reader's, where it has one.
    behind: Option<Route>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Changed(String),
    Requested(Requested<String, Origin>),
    Said(Said),
}

/// What the host tells the desk beside the address.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
#[serde(tag = "type")]
#[ts(rename = "DeskSaid")]
pub enum Said {
    Dock {
        dock: Dock,
    },
    /// The divider between the tiles `before` and `after` set to the shares of these weights, 1
    /// to 3; any other weight changes nothing.
    Resize {
        #[ts(type = "number")]
        before: u64,
        #[ts(type = "number")]
        after: u64,
        shares: [u32; 2],
    },
    /// The room's `w` and `h` in pixels at the 16px root.
    Room {
        w: u32,
        h: u32,
    },
    /// The history's entry before the reader's, told before the address moves.
    Behind {
        address: Option<String>,
    },
}

/// Where a request came from: the tile `key`, or outside every tile (the bar, a crumb).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "DeskOrigin")]
pub enum Origin {
    Tile {
        #[ts(type = "number")]
        key: u64,
    },
    Outside,
}

#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "DeskFlags")]
pub struct Opening {
    pub url: String,
    pub w: u32,
    pub h: u32,
    pub dock: Dock,
}

#[derive(FromJson)]
#[serde(try_from = "Opening")]
pub struct Flags {
    model: Model,
    url: String,
}

impl TryFrom<Opening> for Flags {
    type Error = String;

    /// Refused where the destinations are not a well-formed home.
    fn try_from(o: Opening) -> Result<Flags, String> {
        let mut model = Model::new().map_err(|e| format!("{e:?}"))?;
        model.dock = o.dock;
        model.room = Viewport {
            w: Px(o.w),
            h: Px(o.h),
        };
        Ok(Flags { model, url: o.url })
    }
}

impl Program for Desk {
    type Model = Model;
    type Msg = Msg;
    type Effect = Navigate<String>;
    type Flags = Flags;
    type Slot = Never;
    type Sub = Never;

    fn init(f: Flags) -> (Model, Vec<Navigate<String>>) {
        let Flags { mut model, url } = f;
        let moved = model.changed(&url);
        (model, moved)
    }

    fn update(m: &mut Model, msg: Msg) -> Vec<Navigate<String>> {
        match msg {
            Msg::Changed(url) => m.changed(&url),
            Msg::Requested(r) => vec![m.requested(r)],
            Msg::Said(Said::Dock { dock }) => {
                m.dock = dock;
                m.settle();
                Vec::new()
            }
            Msg::Said(Said::Resize {
                before,
                after,
                shares: [b, a],
            }) => {
                if let (Some(b), Some(a)) = (share(b), share(a)) {
                    m.reshare(before, after, [b, a]);
                }
                Vec::new()
            }
            Msg::Said(Said::Room { w, h }) => {
                m.room = Viewport { w: Px(w), h: Px(h) };
                Vec::new()
            }
            Msg::Said(Said::Behind { address }) => {
                m.behind = address.map(|a| m.read(&a).focused().page().clone());
                Vec::new()
            }
        }
    }

    /// One part, the whole drawing: the host matches its live tiles to the drawing's leaves
    /// itself, since every address read mints fresh ids.
    fn view(m: &Model) -> viewtree::Node<Msg> {
        viewtree::node::foreign(
            "tiles",
            "desk",
            serde_json::to_string(&m.drawing(m.room))
                .expect("a drawing's fields are strings, numbers and lists"),
        )
    }
}

impl Application for Desk {
    type Url = String;
    type Origin = Origin;

    fn url_changed(url: String) -> Msg {
        Msg::Changed(url)
    }

    fn url_requested(request: Requested<String, Origin>) -> Msg {
        Msg::Requested(request)
    }
}

/// The desk says nothing about what state it read: it holds no reading.
impl viewtree::Frontier for Said {
    fn at(&self) -> Option<&viewtree::At> {
        None
    }
}

impl viewtree::host::Hosted for Desk {
    type Told = Navigate<String>;
    fn told(effect: Navigate<String>, _: impl FnMut(Never) -> viewtree::Handle) -> Self::Told {
        effect
    }
    type Input = Said;
    fn input(said: Said, _: impl FnOnce(viewtree::Handle) -> Option<Never>) -> Option<Msg> {
        Some(Msg::Said(said))
    }
    type Reply = Never;
    fn reply(
        reply: Never,
        _: Vec<u8>,
        _: impl FnOnce(viewtree::Handle) -> Option<Never>,
    ) -> Option<Msg> {
        match reply {}
    }
}

/// A row of shares a resize left, keyed by the kinds of the node's free children, so the
/// secretary docked beside them or not changes nothing a person set; the share of the child that
/// holds the secretary is kept beside them.
#[derive(Clone)]
struct Resized {
    kinds: Vec<Kind>,
    free: Vec<Share>,
    pinned: Option<Share>,
}

/// Where the secretary stands beside the focused workspace's pages (`dock::of`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(tag = "type")]
pub enum Dock {
    /// Not beside the pages: the focused workspace is the secretary's own, or nothing shows it.
    Absent,
    /// Docked at the focused workspace's end (`Act::Hold`): drawn beside its pages where the room
    /// holds it, and behind them, one crumb away, where it does not.
    Held { about: String },
}

/// What the host draws, every rectangle in the room's frame: the box the tiles stand in, under
/// the window's chrome and its bar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Drawing {
    pub scroll: Scroller,
    pub tiles: Vec<Drawn>,
    /// Every other leaf, in the tree's order. A host keeps a page it runs while its leaf is here.
    pub behind: Vec<Undrawn>,
    /// How many of them a host keeps running at most.
    #[ts(type = "number")]
    pub keep: usize,
    pub rows: Vec<Crumbs>,
    pub dividers: Vec<Line>,
    pub pinned: Pinned,
    pub bar: Bar,
    pub here: Here,
}

/// A leaf's route, as its print and as data, and whether its page draws the shell's fold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub(crate) struct Here {
    href: String,
    route: Route,
    fold: Fold,
}

impl Here {
    fn of(route: &Route) -> Here {
        Here {
            href: route.href(),
            route: route.clone(),
            fold: route.fold(),
        }
    }
}

/// Where the focused workspace's pinned leaf stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Pinned {
    /// Drawn in the tile `key`; `without` is the address of the tree without it, the focus where
    /// it stood or on the page before it, and, where it stands alone in its workspace, the page it
    /// is about (else the workspace's home), which `under` names.
    Drawn {
        #[ts(type = "number")]
        key: u64,
        route: Route,
        without: String,
        under: Route,
    },
    /// Behind the drawn tiles; `to` is the address of the tree focused on it.
    Behind {
        to: String,
    },
    None,
}

/// A drawn tile; `key` names its element and its program across drawings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Drawn {
    #[ts(type = "number")]
    pub key: u64,
    pub href: String,
    pub route: Route,
    pub page: String,
    pub rect: Area,
    /// Where the page stands in `rect`: all of it, for every page this app has.
    pub fill: Area,
    pub opens: Opens,
}

/// A leaf the tree holds that is not drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Undrawn {
    #[ts(type = "number")]
    pub key: u64,
    pub href: String,
    pub route: Route,
    pub page: String,
}

/// A rectangle in pixels at the 16px root, from the room's top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// One tile alone scrolls the document; tiles drawn together each scroll themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum Scroller {
    Document,
    Tiles,
}

/// A node's crumb row, named by each child's index from the root down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Crumbs {
    #[ts(type = "number[]")]
    pub node: Vec<usize>,
    pub rect: Area,
    /// Every child of the row's node, in its order.
    pub crumbs: Vec<Crumb>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Crumb {
    /// The leaf a tap on it reaches, and the address of the tree focused on it.
    pub href: String,
    pub label: String,
    pub to: String,
    pub at: Stands,
}

/// Where a crumb's child stands against the drawn ones; `Back` is the last before them where
/// Back lands on its page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum Stands {
    Before,
    Back,
    Drawn,
    After,
}

/// A divider between two drawn children of the node at `node`, named by the tiles either side.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Line {
    #[ts(type = "number[]")]
    pub node: Vec<usize>,
    #[ts(type = "number")]
    pub before: u64,
    #[ts(type = "number")]
    pub after: u64,
    pub rect: Area,
    pub axis: Along,
    /// Where it may stand, in order along its axis; `now` indexes the one it stands at.
    pub stops: Vec<Notch>,
    #[ts(type = "number")]
    pub now: usize,
    pub told: String,
}

/// A place a divider snaps to, and the weights either side of it there (`Said::Resize`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub struct Notch {
    pub at: u32,
    pub shares: [u32; 2],
}

fn weight(s: Share) -> u32 {
    u32::from(s.weight())
}

/// The share of `weight`; none for a weight above the desk's steps.
#[must_use]
pub fn share(weight: u32) -> Option<Share> {
    let share = Share::of(u8::try_from(weight).ok()?)?;
    (share <= Policy::default().steps()).then_some(share)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum Along {
    Across,
    Down,
}

/// The arrangement's lengths, from the tokens.
#[must_use]
pub fn measures() -> Measures {
    // `crumb` bounds the destinations the bar shows; a row below the root is drawn whole. The bar's
    // band stands at the top on every viewport and is cut off before the host sees a rectangle.
    // A page's least height is zero, so a short window takes no tile away.
    Measures {
        divider: Px(measure::DIVIDER),
        row: Px(measure::TAP),
        crumb: Px(measure::CRUMB),
        tall: Px(0),
        root_row: RootRow::Top,
    }
}

impl Model {
    /// The root: the bar's destinations, never side by side, each its home page alone.
    ///
    /// # Errors
    ///
    /// `Unfit` where the destinations are not a well-formed home.
    pub fn new() -> Result<Model, Unfit> {
        let part = |r: Route| Part::new(Share::ONE, Tree::Leaf(r));
        let [first, rest @ ..] = Route::destinations();
        let home = Node::new(
            Axis::Across,
            Fit::Never,
            part(first),
            rest.into_iter().map(part).collect(),
            0,
        );
        Tiles::new(home, Policy::default()).map(|tiles| Model {
            tiles,
            resized: Vec::new(),
            dock: Dock::Absent,
            room: Viewport { w: Px(0), h: Px(0) },
            behind: None,
        })
    }

    /// The address moved: the desk's print in its place where the desk reads it otherwise than
    /// it was written (a tree it cannot read).
    fn changed(&mut self, url: &str) -> Vec<Navigate<String>> {
        self.tiles = self.read(url);
        let printed = self.address();
        if printed == url {
            Vec::new()
        } else {
            vec![Navigate::Replace { url: printed }]
        }
    }

    /// The tree an address reads against these tiles, unless it is the address of the tree the
    /// desk holds, whose tiles then stay as they are.
    fn read(&self, url: &str) -> Tiles<Route> {
        let url = forwarded(url);
        let tiles = if url == self.address() {
            self.tiles.clone()
        } else {
            tiles::parse(url.strip_prefix('#').unwrap_or(&url), &self.tiles)
        };
        settled(tiles, &self.dock)
    }

    /// The address a request names: a page opened from its drawn tile by the layout's one rule. A
    /// workspace's home is that workspace, and so is a page opened from a tile no longer drawn and
    /// the secretary, which stands beside its page and no other. A request to push is a new entry
    /// where something new comes into view (`tiles::entry`), and the reader's entry again where it
    /// does not.
    fn requested(&self, r: Requested<String, Origin>) -> Navigate<String> {
        let Requested { from, to } = r;
        let (push, href) = match to {
            Navigate::Push { url } => (true, url),
            Navigate::Replace { url } => (false, url),
        };
        let page = Route::parse(&href).forwarded();
        let leaf = match from {
            Origin::Tile { key } => self.leaf(key),
            Origin::Outside => None,
        };
        let target = match (from, leaf, self.left(&page)) {
            (_, _, Some(id)) => settled(tiles::act(self.tiles.clone(), Act::Focus(id)), &self.dock),
            (Origin::Tile { .. }, Some(id), None)
                if page.home() != page && page.kind() != Kind::Aside =>
            {
                let focused = tiles::act(self.tiles.clone(), Act::Focus(id));
                settled(tiles::follow(focused, page), &self.dock)
            }
            (Origin::Tile { .. }, Some(_) | None, None) => self.read(&page.href()),
            (Origin::Outside, _, None) => self.read(&href),
        };
        let url = address(&target);
        let m = measures();
        match (
            push,
            tiles::entry(&self.shown(), &target, band(self.room, &m), &m),
        ) {
            (true, Entry::Push) => Navigate::Push { url },
            (true, Entry::Replace) | (false, _) => Navigate::Replace { url },
        }
    }

    /// The leaf that focuses the workspace `page` is the home of, where that workspace is not the
    /// focused one: a switch to it leaves what was opened there open. A workspace is the one its
    /// person's page stands in, so the secretary beside that page never changes which it is.
    fn left(&self, page: &Route) -> Option<Id> {
        let d = destination::of(page);
        let place = |l: &Leaf<Route>| destination::of(self.persons(l).page()).route;
        if d.route != *page || d.route == place(self.tiles.focused()) {
            return None;
        }
        self.tiles
            .root()
            .parts()
            .map(|p| self.persons(p.tree.focused()))
            .find(|l| destination::of(l.page()).route == d.route)
            .map(|l| l.id())
    }

    /// The leaf a person stands on where `leaf` is its workspace's focused one: itself, or, for
    /// the secretary, the page before it.
    fn persons(&self, leaf: &Leaf<Route>) -> Leaf<Route> {
        match leaf.page().pin() {
            Pin::Free => leaf.clone(),
            Pin::Pinned => {
                let on = tiles::act(self.tiles.clone(), Act::Focus(leaf.id()));
                tiles::act(on, Act::Close).focused().clone()
            }
        }
    }

    fn settle(&mut self) {
        self.tiles = settled(self.tiles.clone(), &self.dock);
    }

    #[must_use]
    pub fn workspace(&self) -> String {
        self.tiles.workspace().href()
    }

    /// The tree's print, `#` first, without the secretary beside the pages unless it has the
    /// focus.
    #[must_use]
    pub fn address(&self) -> String {
        address(&self.tiles)
    }

    fn print(tiles: &Tiles<Route>) -> String {
        format!("#{}", tiles::print(tiles))
    }

    /// The divider between the tiles `before` and `after` set to `shares`: the two children
    /// beside it take them, and every other child of their node keeps its share. The row of shares
    /// that leaves is what the desk keeps, for every node whose free children are of those kinds,
    /// so a later resize of another divider of the row starts from the row as it stands, no pair
    /// set apart from its row undoes another, and the secretary coming or going keeps them.
    fn reshare(&mut self, before: u64, after: u64, shares: [Share; 2]) {
        let (Some(b), Some(a)) = (self.leaf(before), self.leaf(after)) else {
            return;
        };
        let acted = tiles::act(
            self.shown(),
            Act::Resize {
                before: b,
                after: a,
                shares,
            },
        );
        if let Some(row) = row(acted.root(), b, a) {
            let (kinds, free, pinned) = split(row);
            let kept = self
                .resized
                .iter()
                .position(|r| r.kinds == kinds)
                .map(|i| self.resized.remove(i));
            self.resized.push(Resized {
                kinds,
                free,
                pinned: pinned.or(kept.and_then(|r| r.pinned)),
            });
        }
    }

    #[must_use]
    pub fn tiles(&self) -> &Tiles<Route> {
        &self.tiles
    }

    fn leaf(&self, key: u64) -> Option<Id> {
        self.tiles
            .root()
            .parts()
            .flat_map(|p| p.tree.leaves())
            .map(tiles::Leaf::id)
            .find(|id| id.key() == key)
    }

    /// The tree with the rows of shares set in this tab.
    fn shown(&self) -> Tiles<Route> {
        self.tiles.clone().reshared(&|n: &Node<Leaf<Route>>| {
            let (kinds, _, _) = split(n);
            let r = self.resized.iter().find(|r| r.kinds == kinds)?;
            let mut free = r.free.iter();
            n.parts()
                .map(|p| {
                    if p.holds_pinned() {
                        Some(r.pinned.unwrap_or(p.share))
                    } else {
                        free.next().copied()
                    }
                })
                .collect()
        })
    }

    /// The address of the tree focused on the leaf `id`.
    fn focused_on(&self, id: Id) -> String {
        address(&tiles::act(self.tiles.clone(), Act::Focus(id)))
    }

    /// A crumb of a row: its leaf's route, and the address of the tree focused on that leaf.
    fn crumb(&self, c: &tiles::Crumb<Route>, last: bool) -> Crumb {
        let back = last && self.behind.as_ref().is_none_or(|b| *b == c.page);
        Crumb {
            href: c.page.href(),
            label: destination::word(&c.page).to_owned(),
            to: self.focused_on(c.to),
            at: match (c.at, back) {
                (At::Before, true) => Stands::Back,
                (At::Before, false) => Stands::Before,
                (At::Drawn, _) => Stands::Drawn,
                (At::After, _) => Stands::After,
            },
        }
    }

    /// Where the focused workspace's pinned leaf stands in a drawing of `drawn` leaves.
    fn pinned(&self, drawn: &[Id]) -> Pinned {
        let leaves = self.tiles.root().focus.tree.leaves();
        let Some(pin) = leaves.last().filter(|l| l.page().pin() == Pin::Pinned) else {
            return Pinned::None;
        };
        let focused = self.tiles.focused().id() == pin.id();
        let drawn_ = |without: String, under: &Route| Pinned::Drawn {
            key: pin.id().key(),
            route: pin.page().clone(),
            without,
            under: under.clone(),
        };
        match (drawn.contains(&pin.id()), focused, leaves.len()) {
            (true, true, 1) => {
                let under = pin
                    .page()
                    .subject()
                    .unwrap_or_else(|| self.tiles.workspace());
                drawn_(under.href(), &under)
            }
            (true, true, _) => {
                let closed = tiles::act(self.tiles.clone(), Act::Close);
                drawn_(Model::print(&closed), closed.focused().page())
            }
            (true, false, _) => drawn_(self.address(), self.tiles.focused().page()),
            (false, _, _) => Pinned::Behind {
                to: Model::print(&tiles::act(self.tiles.clone(), Act::Focus(pin.id()))),
            },
        }
    }

    /// `arrange` for the room the tiles stand in, with each tile's route.
    #[must_use]
    pub fn drawing(&self, room: Viewport) -> Drawing {
        let m = measures();
        let at = band(room, &m);
        let shown = self.shown();
        let Arranged {
            tiles,
            dividers,
            rows,
        } = tiles::arrange(&shown, at, &m);
        let area = |r: Rect| Area {
            x: r.x.0,
            y: (r.y - m.row).0,
            w: r.w.0,
            h: r.h.0,
        };
        let scroll = if tiles.len() == 1 {
            Scroller::Document
        } else {
            Scroller::Tiles
        };
        let behind = shown
            .root()
            .parts()
            .flat_map(|p| p.tree.leaves())
            .filter(|l| tiles.iter().all(|t| t.id != l.id()))
            .map(|l| Undrawn {
                key: l.id().key(),
                href: l.page().href(),
                route: l.page().clone(),
                page: l.page().page(),
            })
            .collect();
        let drawn: Vec<Id> = tiles.iter().map(|t| t.id).collect();
        Drawing {
            scroll,
            behind,
            keep: Route::destinations().len() - 1 + usize::from(shown.policy().most().get()),
            pinned: self.pinned(&drawn),
            bar: bar(&rows),
            here: Here::of(self.tiles.focused().page()),
            tiles: tiles
                .into_iter()
                .map(|t| Drawn {
                    key: t.id.key(),
                    href: t.page.href(),
                    route: t.page.clone(),
                    page: t.page.page(),
                    rect: area(t.rect),
                    fill: area(t.fill),
                    opens: match t.opens {
                        tiles::Opens::Beside => Opens::Beside,
                        tiles::Opens::Over => Opens::Over,
                    },
                })
                .collect(),
            rows: rows
                .into_iter()
                .filter(|r| !r.node.is_empty())
                .map(|r| {
                    let all: Vec<&tiles::Crumb<Route>> = r.shown.iter().chain(&r.more).collect();
                    let last = all.iter().rposition(|c| c.at == At::Before);
                    Crumbs {
                        rect: area(r.rect),
                        crumbs: all
                            .iter()
                            .enumerate()
                            .map(|(i, c)| self.crumb(c, Some(i) == last))
                            .collect(),
                        node: r.node,
                    }
                })
                .collect(),
            dividers: dividers
                .into_iter()
                .map(|d| {
                    let rect = area(d.rect);
                    line(d, m.row, rect)
                })
                .collect(),
        }
    }
}

/// The root's crumb row as the bar draws it.
fn bar(rows: &[tiles::Row<Route>]) -> Bar {
    let tab = |c: &tiles::Crumb<Route>| destination::tab(&c.page, c.at == At::Drawn);
    rows.iter()
        .find(|r| r.node.is_empty())
        .map(|r| Bar {
            shown: r.shown.iter().map(tab).collect(),
            more: r.more.iter().map(tab).collect(),
        })
        .unwrap_or_default()
}

/// The viewport `arrange` is given for a room: the bar's band stands above it.
fn band(room: Viewport, m: &Measures) -> Viewport {
    Viewport {
        w: room.w,
        h: room.h + m.row,
    }
}

/// A divider as the host draws it, its stops in the room's frame: one across stands in the room's
/// frame already, and one down is a crumb row's height lower.
fn line(d: tiles::Divider, row: Px, rect: Area) -> Line {
    let row = match d.axis {
        Axis::Across => Px(0),
        Axis::Down => row,
    };
    Line {
        told: told(d.axis, d.stops.get(d.now).map(|s| s.shares.map(weight))),
        before: d.before.key(),
        after: d.after.key(),
        rect,
        axis: match d.axis {
            Axis::Across => Along::Across,
            Axis::Down => Along::Down,
        },
        now: d.now,
        stops: d
            .stops
            .into_iter()
            .map(|s| Notch {
                at: (s.at - row).0,
                shares: s.shares.map(weight),
            })
            .collect(),
        node: d.node,
    }
}

/// Where a divider stands, in a person's words, from the weights either side of its stop, left
/// to right and top to bottom; a right-to-left page is not handled.
fn told(axis: Axis, shares: Option<[u32; 2]>) -> String {
    let [a, b] = shares.unwrap_or([1, 1]);
    // Weights of 1 to 3 share no factor but when equal.
    let g = if a == b { a } else { 1 };
    let part = match (a / g, b / g) {
        (1, 3) => "a quarter".to_owned(),
        (1, 2) => "a third".to_owned(),
        (2, 3) => "two fifths".to_owned(),
        (1, 1) => "half".to_owned(),
        (3, 2) => "three fifths".to_owned(),
        (2, 1) => "two thirds".to_owned(),
        (3, 1) => "three quarters".to_owned(),
        _ => format!("{a} to {b}"),
    };
    let first = match axis {
        Axis::Across => "The left page",
        Axis::Down => "The upper page",
    };
    format!("{first} takes {part}")
}

/// `url` with its head forwarded (`Route::forwarded`): the head is the text before the last `~`
/// where the text after it starts as a tree does, else the whole.
fn forwarded(url: &str) -> String {
    let (head, tree) = match url.rfind('~') {
        Some(k) if url[k + 1..].starts_with(['|', '-']) => (&url[..k], &url[k..]),
        Some(_) | None => (url, ""),
    };
    let route = Route::parse(head);
    let moved = route.clone().forwarded();
    if moved == route {
        url.to_owned()
    } else {
        format!("{}{tree}", moved.href())
    }
}

/// The tree's print, `#` first, without the secretary beside the pages unless it has the focus.
fn address(tiles: &Tiles<Route>) -> String {
    Model::print(&tiles::act(tiles.clone(), Act::Release))
}

/// The tree made to hold what the say says: the secretary held at the focused workspace's end or
/// let go, and let go from every other workspace; one that has the focus is the person's and
/// stays.
fn settled(tiles: Tiles<Route>, dock: &Dock) -> Tiles<Route> {
    let act = match dock {
        Dock::Absent => Act::Release,
        Dock::Held { about } => Act::Hold(Route::Aside {
            about: about.clone(),
        }),
    };
    tiles::act(tiles, act)
}

/// A node's free children by the kind of the leaf each shows, their shares, and the share of the
/// child that holds the secretary.
fn split(n: &Node<Leaf<Route>>) -> (Vec<Kind>, Vec<Share>, Option<Share>) {
    let (pinned, free): (Vec<_>, Vec<_>) = n.parts().partition(|p| p.holds_pinned());
    (
        free.iter()
            .map(|p| p.tree.focused().page().kind())
            .collect(),
        free.iter().map(|p| p.share).collect(),
        pinned.first().map(|p| p.share),
    )
}

/// The node whose child holding `before` stands right before its child holding `after`.
fn row(n: &Node<Leaf<Route>>, before: Id, after: Id) -> Option<&Node<Leaf<Route>>> {
    let holds = |id: Id| {
        n.parts()
            .position(|p| p.tree.leaves().iter().any(|l| l.id() == id))
    };
    match (holds(before), holds(after)) {
        (Some(i), Some(j)) if j == i + 1 => Some(n),
        (Some(i), Some(j)) if i == j => n.parts().nth(i).and_then(|p| match &p.tree {
            Tree::Node(c) => row(c, before, after),
            Tree::Leaf(_) => None,
        }),
        (Some(_) | None, Some(_) | None) => None,
    }
}
