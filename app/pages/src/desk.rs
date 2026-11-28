//! The app's tiles: the bar's destinations as the root's workspaces and a page's route as a
//! leaf, arranged for the room the tiles stand in and drawn by the host
//! (`web/src/shell/tiles.ts`), which decides nothing.
//!
//! The desk is the app's one `viewtree::Application`. The address is the tree's print, a bare
//! hash wherever the tree is a workspace's home or a home with one page opened from it.
//!
//! The secretary beside a page is the pinned leaf `Route::Aside`, which the shell holds or lets go
//! by its `Dock` say (`web/src/chat/aside.ts`), never by the width, through the module's `Hold`
//! and `Release`. The address carries it only where it has the focus, so every hash a person has
//! prints as before whether it stands or not.

use serde::{Deserialize, Serialize};
use tiles::{
    Act, Arranged, At, Axis, Fit, Home, Id, Leaf, Measures, Node, Page, Part, Pin, Policy, Px,
    Rect, RootRow, Share, Tiles, Tree, Unfit, Viewport,
};
use ts_rs::TS;
use viewtree::{Application, Navigate, Program, Requested};

use crate::measure;
use crate::route::{Kind, Route};
use crate::runtime::{Never, Opens};

pub struct Desk;

pub struct Model {
    tiles: Tiles<Route>,
    /// The shares set at dividers in this tab, each row a resize left, drawn on every node whose
    /// children are of its kinds. The address does not carry them.
    resized: Vec<Resized>,
    dock: Dock,
    room: Viewport,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Changed(String),
    Requested(Requested<String, Origin>),
    Said(Said),
}

/// What the host tells the desk beside the address.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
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

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(rename = "DeskFlags")]
pub struct Opening {
    pub url: String,
    pub w: u32,
    pub h: u32,
    pub dock: Dock,
}

#[derive(Deserialize)]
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

impl viewtree::host::Hosted for Desk {
    type Input = Said;
    fn input(said: Said) -> Msg {
        Msg::Said(said)
    }
    type Reply = Never;
    fn reply(reply: Never, _: Vec<u8>) -> Msg {
        match reply {}
    }
}

/// A row of shares a resize left, keyed by the kinds of the node's free children, so the
/// secretary docked beside them or not changes nothing a person set; the share of the child that
/// holds the secretary is kept beside them.
struct Resized {
    kinds: Vec<Kind>,
    free: Vec<Share>,
    pinned: Option<Share>,
}

/// What the shell says of the secretary beside the focused workspace's pages, from the page's
/// reference, the conversation's talk about it and the person's presses.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "type")]
pub enum Dock {
    /// Not beside the pages: the focused workspace is the secretary's own, or nothing shows it.
    Absent,
    /// Docked at the focused workspace's end (`Act::Hold`): drawn beside its pages where the room
    /// holds it, and behind them, one crumb away, where it does not.
    Held { about: String },
}

/// What the host draws, every rectangle in the room's frame: the box the tiles stand in, under
/// the window's chrome. The root's row is the bar, which the window's chrome draws (`nav.ts`), so
/// it is not here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Drawing {
    pub scroll: Scroller,
    pub tiles: Vec<Drawn>,
    /// Every other leaf the tree holds, in its order: a page behind a drawn one, and each page of
    /// the workspaces not drawn. A host keeps a page it has running while its leaf is here.
    pub behind: Vec<Undrawn>,
    /// How many of them a host keeps running at most: each workspace's page but the drawn one's,
    /// and those a workspace holds behind its drawn page.
    #[ts(type = "number")]
    pub keep: usize,
    pub rows: Vec<Crumbs>,
    pub dividers: Vec<Line>,
    pub pinned: Pinned,
    /// The focused workspace, as the bar's link to it, `#` first: the bar lights it before any page
    /// of it has drawn.
    pub workspace: String,
}

/// Where the focused workspace's pinned leaf stands, with the address a door to it or from it
/// goes to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Pinned {
    /// Drawn in the tile `key`, its leaf's route `href`; `without` is the address of the tree
    /// without it, the focus where it stood or on the page before it, and, where it stands alone
    /// in its workspace, the page it is about (else the workspace's home).
    Drawn {
        #[ts(type = "number")]
        key: u64,
        href: String,
        without: String,
        /// The route `without` has the focus on, `#` first.
        under: String,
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
    /// The leaf's route, `#` first.
    pub href: String,
    pub rect: Area,
    /// Where the page stands in `rect`: all of it, for every page this app has.
    pub page: Area,
    pub opens: Opens,
}

/// A leaf the tree holds that is not drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Undrawn {
    #[ts(type = "number")]
    pub key: u64,
    /// The leaf's route, `#` first.
    pub href: String,
}

/// A rectangle in pixels at the 16px root, from the room's top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// One tile alone scrolls the document, so a phone's browser hides its address bar; tiles drawn
/// together each scroll themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum Scroller {
    Document,
    Tiles,
}

/// A node's crumb row, named by the node's place: each child's index from the root down.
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
    /// The route of the leaf a tap on it reaches, `#` first.
    pub href: String,
    /// The address of the tree focused on that leaf, `#` first.
    pub to: String,
    pub at: Stands,
}

/// Where a crumb's child stands against the drawn ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum Stands {
    Before,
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
}

/// A place a divider snaps to: its start along its axis in the room's frame, and the weights, 1
/// to 3, of the shares either side of it there, which a `Said::Resize` takes back.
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

/// The arrangement's lengths, from the tokens. A crumb row below the root shows every crumb. The
/// bar's band stands at the top on every viewport (`RootRow::Top`), a phone's too: the chrome
/// places the bar, and the band is cut off before the host sees a rectangle. Every page's least
/// height is zero, so a short window takes no tile away: every tile scrolls, and a tablet's
/// keyboard must not unmount the list beside a todo. A node down (`Below`) brings a least height
/// back.
#[must_use]
pub fn measures() -> Measures {
    Measures {
        divider: Px(measure::DIVIDER),
        row: Px(measure::TAP),
        crumb: Px(0),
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
        let tiles = if url == self.address() {
            self.tiles.clone()
        } else {
            tiles::parse(url.strip_prefix('#').unwrap_or(url), &self.tiles)
        };
        settled(tiles, &self.dock)
    }

    /// The address a request names, as the entry it asked for: a page opened from its drawn tile
    /// by the layout's one rule. A workspace's home is that workspace, and so is a page opened
    /// from a tile no longer drawn and the secretary, which stands beside its page and no other.
    fn requested(&self, r: Requested<String, Origin>) -> Navigate<String> {
        let Requested { from, to } = r;
        to.map(|href| {
            let page = Route::parse(&href);
            let leaf = match from {
                Origin::Tile { key } => self.leaf(key),
                Origin::Outside => None,
            };
            match (from, leaf) {
                (Origin::Tile { .. }, Some(id))
                    if page.home() != page && page.kind() != Kind::Aside =>
                {
                    let focused = tiles::act(self.tiles.clone(), Act::Focus(id));
                    address(&settled(tiles::follow(focused, page), &self.dock))
                }
                (Origin::Tile { .. }, Some(_) | None) => address(&self.read(&page.href())),
                (Origin::Outside, _) => address(&self.read(&href)),
            }
        })
    }

    fn settle(&mut self) {
        self.tiles = settled(self.tiles.clone(), &self.dock);
    }

    #[must_use]
    pub fn workspace(&self) -> String {
        self.tiles.workspace().href()
    }

    /// The tree's print, `#` first, without the secretary beside the pages unless it has the
    /// focus: the shell holds it, and the address names what a person opened.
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

    /// A crumb of a row: its leaf's route, and the address of the tree focused on that leaf.
    fn crumb(&self, c: &tiles::Crumb<Route>) -> Crumb {
        let focused = tiles::act(self.tiles.clone(), Act::Focus(c.to));
        Crumb {
            href: c.page.href(),
            to: address(&focused),
            at: match c.at {
                At::Before => Stands::Before,
                At::Drawn => Stands::Drawn,
                At::After => Stands::After,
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
            href: pin.page().href(),
            without,
            under: under.href(),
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
        let at = Viewport {
            w: room.w,
            h: room.h + m.row,
        };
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
            })
            .collect();
        let drawn: Vec<Id> = tiles.iter().map(|t| t.id).collect();
        Drawing {
            scroll,
            behind,
            keep: Route::destinations().len() - 1 + usize::from(shown.policy().most().get()),
            pinned: self.pinned(&drawn),
            workspace: self.workspace(),
            tiles: tiles
                .into_iter()
                .map(|t| Drawn {
                    key: t.id.key(),
                    href: t.page.href(),
                    rect: area(t.rect),
                    page: area(t.fill),
                    opens: match t.opens {
                        tiles::Opens::Beside => Opens::Beside,
                        tiles::Opens::Over => Opens::Over,
                    },
                })
                .collect(),
            rows: rows
                .into_iter()
                .filter(|r| !r.node.is_empty())
                .map(|r| Crumbs {
                    rect: area(r.rect),
                    crumbs: r
                        .shown
                        .iter()
                        .chain(&r.more)
                        .map(|c| self.crumb(c))
                        .collect(),
                    node: r.node,
                })
                .collect(),
            dividers: dividers
                .into_iter()
                .map(|d| {
                    let row = match d.axis {
                        Axis::Across => Px(0),
                        Axis::Down => m.row,
                    };
                    Line {
                        before: d.before.key(),
                        after: d.after.key(),
                        rect: area(d.rect),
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
                })
                .collect(),
        }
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
