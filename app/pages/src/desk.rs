//! The app's one `viewtree::Application`: the bar's destinations are the root's workspaces and a
//! page's route is a leaf, arranged for the room and drawn by the host. The address is the tree's
//! print, bare where the tree is a workspace's home or a home with one page opened from it. The
//! secretary beside a page is the pinned leaf `Route::Aside`, held by the `Dock` (`dock::of`).

use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use tiles::{Act, Entry, Measures, Policy, Px, RootRow, Tabs, Tiles, Tree, Unfit, Viewport};
use tileshost::{Dressed, Painted, Pinned, Pull, Stands, Way};
use ts_rs::TS;
use viewtree::{Application, Navigate, Program, Requested};

use crate::destination::{self, Bar};
use crate::measure;
use crate::route::{Fold, Route};
use prosopon::Never;

pub struct Desk;

#[derive(Clone)]
pub struct Model {
    /// The tree on the screen, with where its lines stand. The address does not carry the lines.
    tiles: Tiles<Route>,
    dock: Dock,
    room: Viewport,
    /// The tree of the history's entry before the reader's, where it has one.
    behind: Option<Tiles<Route>>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Changed(String),
    Requested(Requested<String, Origin>),
    Said(Said),
    /// The person did `by` with the divider between the tiles `line`, and let it go.
    Pull {
        line: (u64, u64),
        by: Pull,
    },
}

/// What the host tells the desk beside the address.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
#[serde(tag = "type")]
#[ts(rename = "DeskSaid")]
pub enum Said {
    Dock {
        dock: Dock,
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
            Msg::Pull { line, by } => {
                m.tiles = m.pulled(line, by);
                Vec::new()
            }
            Msg::Said(Said::Room { w, h }) => {
                m.room = Viewport { w: Px(w), h: Px(h) };
                Vec::new()
            }
            Msg::Said(Said::Behind { address }) => {
                m.behind = address.map(|a| m.read(&a));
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
    pub(crate) back: Option<Back>,
}

/// The strip's way back, named by the page it goes to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[ts(rename = "DeskBack")]
pub(crate) struct Back {
    pub(crate) label: String,
    pub(crate) to: String,
    pub(crate) by: By,
}

/// `Behind` is the page the history's entry before the reader's has in focus, or the page that a
/// talk alone on the screen covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[ts(rename = "DeskBackBy")]
pub(crate) enum By {
    Behind,
    Link,
}

/// The arrangement's lengths, from the tokens.
#[must_use]
pub fn measures() -> Measures {
    // `crumb` bounds the destinations the bar shows. No row takes room: the strip has the way back
    // and the tabs, so the arrangement gives the crumbs and draws none.
    // Where pages have no room side by side the focused one is drawn alone: no height is enough
    // for a stack, so a phone shows one page.
    Measures {
        divider: Px(measure::DIVIDER),
        row: Px(0),
        crumb: Px(measure::CRUMB),
        tall: Px(u32::MAX),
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
        let [first, rest @ ..] = Route::destinations();
        let rest = rest.into_iter().map(Tree::Leaf).collect();
        let home = Tabs::new(Tree::Leaf(first), rest, 0);
        Tiles::new(home, Policy::default()).map(|tiles| Model {
            tiles,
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
        let url = &unweighted(url);
        let tiles = if *url == self.address() {
            self.tiles.clone()
        } else {
            tiles::parse(bare(url), &self.tiles)
        };
        settled(tiles, &self.dock)
    }

    /// The address a request names. A link in a drawn tile opens its page from that tile, in the
    /// tab the tile stands in. A press outside every tile (the bar, a crumb, the palette, a key) is
    /// the layout's to read (`tiles::go`). A request to push is a new entry where something new comes
    /// into view (`tiles::entry`), and the reader's entry again where it does not.
    fn requested(&mut self, r: Requested<String, Origin>) -> Navigate<String> {
        let Requested { from, to } = r;
        let (push, href) = match to {
            Navigate::Push { url } => (true, url),
            Navigate::Replace { url } => (false, url),
        };
        let leaf = match from {
            Origin::Tile { key } => self.tiles.by_key(key),
            Origin::Outside => None,
        };
        let target = match leaf {
            Some(id) => {
                let from = tiles::act(self.tiles.clone(), Act::Focus(id));
                tiles::follow(from, Route::parse(&href))
            }
            None => tiles::go(bare(&href), &self.tiles),
        };
        let target = settled(target, &self.dock);
        let url = address(&target);
        let m = measures();
        let room = Viewport {
            w: self.room.w,
            h: self.room.h + m.row,
        };
        let entry = tiles::entry(&self.tiles, &target, room, &m);
        // The address carries no line: the tree acted on is kept, so its print reads as itself.
        self.tiles = target;
        match (push, entry) {
            (true, Entry::Push) => Navigate::Push { url },
            (true, Entry::Replace) | (false, _) => Navigate::Replace { url },
        }
    }

    /// The tiles as they stand once `by` is done with the divider between the tiles `line`; the
    /// same tiles where the room draws no such divider.
    fn pulled(&self, line: (u64, u64), by: Pull) -> Tiles<Route> {
        tileshost::pull(&self.tiles, self.room, &measures(), line, by)
    }

    /// The drawing while the divider between the tiles `line` is held there: nothing is kept.
    #[must_use]
    pub fn pulling(&self, line: (u64, u64), by: Pull) -> Shown {
        self.shows(&self.pulled(line, by), self.room)
    }

    fn settle(&mut self) {
        self.tiles = settled(self.tiles.clone(), &self.dock);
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
        self.shows(&self.tiles, room)
    }

    fn shows(&self, tiles: &Tiles<Route>, room: Viewport) -> Shown {
        let Painted { drawing, root } = tileshost::draw(
            tiles,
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
            back: self.back(&drawing),
            drawing,
            bar: root
                .map(|r| Bar {
                    shown: r.shown.iter().map(tab).collect(),
                    more: r.more.iter().map(tab).collect(),
                })
                .unwrap_or_default(),
            here: Face::of(tiles.focused().page()),
        }
    }

    /// The page a talk alone on the screen covers; else the nearest crumb before the drawn pages, of
    /// the leftmost row that has one; else the list the leftmost page took the place of, the reader's
    /// own search of it where the history has that one behind; else nothing, and nothing where that
    /// list stands in the row already.
    fn back(&self, drawing: &tileshost::Drawing<Face>) -> Option<Back> {
        if let (
            [alone],
            Pinned::Drawn {
                key,
                without,
                under,
                ..
            },
        ) = (&drawing.tiles[..], &drawing.pinned)
            && alone.key == *key
        {
            return Some(Back {
                label: under.label.clone(),
                to: without.clone(),
                by: By::Behind,
            });
        }
        let mut rows: Vec<_> = drawing.rows.iter().collect();
        rows.sort_by_key(|r| (r.rect.x, r.rect.y));
        let crumb = rows.iter().find_map(|r| {
            let before = r.crumbs.iter().take_while(|c| c.at != Stands::Drawn);
            before.last()
        });
        if let Some(c) = crumb {
            return Some(Back {
                label: c.leaf.label.clone(),
                to: c.to.clone(),
                by: match c.at {
                    Stands::Back => By::Behind,
                    Stands::Before | Stands::Drawn | Stands::After => By::Link,
                },
            });
        }
        let leftmost = drawing.tiles.iter().min_by_key(|t| (t.rect.x, t.rect.y))?;
        let list = destination::parent(&leftmost.leaf.route)?;
        let same = |r: &Route| std::mem::discriminant(r) == std::mem::discriminant(&list);
        let drawn = drawing.tiles.iter().map(|t| &t.leaf);
        let rowed = rows.iter().flat_map(|r| &r.crumbs).map(|c| &c.leaf);
        if drawn.chain(rowed).any(|l| same(&l.route)) {
            return None;
        }
        let behind = self.behind.as_ref().filter(|b| same(b.focused().page()));
        let by = behind.map_or(By::Link, |_| By::Behind);
        let label = destination::word(&list).to_owned();
        let to = if let Some(b) = behind {
            address(b)
        } else {
            let at = Act::Focus(self.tiles.by_key(leftmost.key)?);
            address(&tiles::follow(tiles::act(self.tiles.clone(), at), list))
        };
        Some(Back { label, to, by })
    }
}

/// An address as it is read. One kept from when a part had a weight, in the browser's history, has
/// digits after a `(` or `,` of its tree, which no address prints. The tree is what follows the
/// last `~` and starts as a row does; any other `~` is the page's own, as the layout reads it.
fn unweighted(url: &str) -> String {
    let tree = url
        .rsplit_once('~')
        .filter(|(_, tree)| tree.starts_with(['|', '-']));
    let Some((head, tree)) = tree else {
        return url.to_owned();
    };
    let mut opens = false;
    let tree: String = tree
        .chars()
        .filter(|c| {
            let weight = opens && c.is_ascii_digit();
            opens = weight || matches!(c, '(' | ',');
            !weight
        })
        .collect();
    format!("{head}~{tree}")
}

/// An address without its `#`, as the layout reads it.
fn bare(url: &str) -> &str {
    url.strip_prefix('#').unwrap_or(url)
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
