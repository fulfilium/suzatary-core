//! The app's one `viewtree::Application`: the bar's destinations are the root's workspaces and a
//! page's route is a leaf, arranged for the room and drawn by the host. The address is the tree's
//! print, bare where the tree is a workspace's home or a home with one page opened from it. The
//! secretary beside a page is the pinned leaf `Route::Aside`, held by the `Dock` (`dock::of`).

use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use tiles::{
    Act, Axis, Entry, Fit, Home, Id, Leaf, Measures, Node, Page, Part, Pin, Policy, Px, RootRow,
    Share, Tiles, Tree, Unfit, Viewport,
};
use tileshost::{Dressed, Painted, Shares, Way};
use ts_rs::TS;
use viewtree::{Application, Navigate, Program, Requested};

use crate::destination::{self, Bar};
use crate::measure;
use crate::route::{Fold, Kind, Route};
use prosopon::Never;

pub struct Desk;

#[derive(Clone)]
pub struct Model {
    tiles: Tiles<Route>,
    /// The shares set at dividers in this tab. The address does not carry them.
    shares: Shares<Kind>,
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
                shares,
            }) => {
                m.shares.set(&m.tiles, before, after, shares);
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

impl viewtree::Frontier for Said {
    fn at(&self) -> viewtree::ReadAt {
        viewtree::ReadAt::Unsaid
    }
}

/// A move of the address, which nothing answers.
#[derive(Serialize)]
#[serde(transparent)]
pub struct Told(Navigate<String>);

impl viewtree::Answerable for Told {
    fn answerer(&self) -> Option<viewtree::Answerer> {
        None
    }
}

impl viewtree::host::Hosted for Desk {
    type Told = Told;
    fn told(effect: Navigate<String>, _: impl FnMut(Never) -> viewtree::Handle) -> Told {
        Told(effect)
    }
    type Input = Said;
    fn input(said: Said, _: impl FnOnce(viewtree::Handle) -> Option<Never>) -> Option<Msg> {
        Some(Msg::Said(said))
    }
    type Reply = viewtree::node::Never;
    fn reply(
        reply: viewtree::node::Never,
        _: Vec<u8>,
        _: impl FnOnce(viewtree::Handle) -> Option<Never>,
    ) -> Option<Msg> {
        match reply {}
    }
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

/// What the app adds to each leaf the host draws: its address, its label, its route as data and whether
/// that page draws the shell's fold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "DeskLeaf")]
pub struct Face {
    href: String,
    label: String,
    route: Route,
    fold: Fold,
}

impl Face {
    /// The leaf that stands for `route` itself: the focused leaf, which carries what the address says.
    fn of(route: &Route) -> Face {
        Face {
            href: route.href(),
            label: destination::word(route).to_owned(),
            route: route.clone(),
            fold: route.fold(),
        }
    }

    /// The address the leaf stands at.
    #[must_use]
    pub fn href(&self) -> &str {
        &self.href
    }
}

impl Dressed for Route {
    type Leaf = Face;

    /// A page is one running page whatever the address adds to it (`Route::page`), and the host keeps a page by its leaf.
    fn leaf(&self) -> Face {
        Face::of(&Route::parse(&self.page()))
    }

    fn href(&self) -> String {
        Route::href(self)
    }

    fn subject(&self) -> Option<Route> {
        Route::subject(self)
    }
}

/// What the desk's view hands the host: the host's drawing, the bar beside it and the focused
/// leaf.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Shown {
    pub drawing: tileshost::Drawing<Face>,
    pub bar: Bar,
    pub here: Face,
}

/// The arrangement's lengths, from the tokens.
#[must_use]
pub fn measures() -> Measures {
    // `crumb` bounds the destinations the bar shows; a row below the root is drawn whole. The bar's
    // band stands at the top on every viewport and is cut off before the host sees a rectangle.
    // Pages that have no room side by side stand one over the other where each gets `tall`, and
    // the focused one is drawn alone where they do not.
    Measures {
        divider: Px(measure::DIVIDER),
        row: Px(measure::TAP),
        crumb: Px(measure::CRUMB),
        tall: Px(320),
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
            shares: Shares::default(),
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
            Origin::Tile { key } => self.tiles.by_key(key),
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
            tiles::entry(
                &self.shares.shown(&self.tiles),
                &target,
                Viewport {
                    w: self.room.w,
                    h: self.room.h + m.row,
                },
                &m,
            ),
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

    #[must_use]
    pub fn tiles(&self) -> &Tiles<Route> {
        &self.tiles
    }

    /// The tiles as the room draws them, with the bar and the focused leaf beside.
    #[must_use]
    pub fn drawing(&self, room: Viewport) -> Shown {
        let Painted { drawing, root } = tileshost::draw(
            &self.tiles,
            &self.shares,
            room,
            &Way {
                measures: measures(),
                print: &Model::print,
                behind: self.behind.as_ref(),
                kept: Route::destinations().len() - 1,
            },
        );
        let tab = |c: &tiles::Crumb<Route>| destination::tab(&c.page, c.at == tiles::At::Drawn);
        Shown {
            drawing,
            bar: root
                .map(|r| Bar {
                    shown: r.shown.iter().map(tab).collect(),
                    more: r.more.iter().map(tab).collect(),
                })
                .unwrap_or_default(),
            here: Face::of(self.tiles.focused().page()),
        }
    }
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
