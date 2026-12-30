//! The app's one `viewtree::Application`: a `tiles::Desk` of the app's pages, arranged for the room and
//! drawn by the host. Beside it stands the page the secretary is about: the last one that had the
//! focus and is not the secretary's own (`Route::Aside`).

use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use tiles::{Act, Entry, Measures, Policy, Px, Viewport};
use tileshost::{App, Drawing, Dressed, Pull, Stands, Way};
use ts_rs::TS;
use viewtree::{Application, Navigate, Program, Requested};

use crate::destination::{self, Bar, Standing};
use crate::measure;
use crate::route::{Fold, Route};
use prosopon::Never;

pub struct Desk;

#[derive(Clone)]
pub struct Model {
    /// The desk on the screen, with where its lines stand and the ways of the applications no pane
    /// shows. The address carries neither.
    tiles: tiles::Desk<Route>,
    /// The last page in focus that is not the secretary's.
    about: Route,
    room: Viewport,
}

/// What the device keeps of a desk.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    desk: tiles::Saved<Route>,
    about: Route,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Changed(String),
    Requested(Requested<String, Origin>),
    Said(Said),
    /// A line moved and let go.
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
    /// The room's `w` and `h` in pixels at the 16px root.
    Room { w: u32, h: u32 },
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
    /// `Shown::kept` as the device last kept it.
    pub kept: Option<String>,
}

#[derive(FromJson)]
#[serde(from = "Opening")]
pub struct Flags {
    model: Model,
    url: String,
}

impl From<Opening> for Flags {
    fn from(o: Opening) -> Flags {
        let mut model = Model::new(o.kept.as_deref());
        model.room = Viewport {
            w: Px(o.w),
            h: Px(o.h),
        };
        Flags { model, url: o.url }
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
            Msg::Pull { line, by } => {
                m.tiles = m.pulled(line, by);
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
            label: destination::word(route),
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
}

/// What the desk's view hands the host: the host's drawing, what stands around it, and the focused leaf.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Shown {
    pub drawing: Drawing<Face>,
    pub bar: Bar,
    /// The applications a pane of their own has room for beside the focused one.
    pub beside: Vec<Beside>,
    pub(crate) secretary: Secretary,
    pub here: Face,
    /// The page the secretary beside a page is about.
    pub about: Face,
    /// What the device keeps, for the next `Opening`.
    pub kept: String,
}

/// An application, and the address of the desk that has it in a pane beside the focused one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[ts(rename = "DeskBeside")]
pub struct Beside {
    pub label: String,
    pub to: String,
}

/// Where the press that shows the secretary about the page in focus goes: beside that page where the
/// room has a pane for it, else in its place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[serde(tag = "type")]
#[ts(rename = "DeskSecretary")]
pub(crate) enum Secretary {
    /// The secretary is on the screen, or the page in focus is one of its own.
    Here,
    Opens {
        to: String,
    },
}

/// The arrangement's lengths, from the tokens.
#[must_use]
pub fn measures() -> Measures {
    // Where pages have no room side by side the focused one is drawn alone: no height is enough
    // for a stack, so a phone shows one page.
    Measures {
        divider: Px(measure::DIVIDER),
        row: Px(measure::CRUMBS),
        crumb: Px(0),
        tall: Px(u32::MAX),
    }
}

/// The tabs the bar holds at `w`, a place left for More.
const fn holds(w: Px) -> usize {
    (w.0 / measure::CRUMB).saturating_sub(1) as usize
}

impl Model {
    /// The desk the device kept, or the bar's first application alone where it kept none this build
    /// reads.
    #[must_use]
    pub fn new(kept: Option<&str>) -> Model {
        let first = Route::Todos;
        let new = tiles::Desk::new(&first, Policy::default());
        let kept = kept.and_then(|k| serde_json::from_str::<Kept>(k).ok());
        let (tiles, about) = kept
            .and_then(|k| Some((tiles::load(&k.desk, &new).ok()?, k.about)))
            .unwrap_or((new, first));
        Model {
            tiles,
            about,
            room: Viewport { w: Px(0), h: Px(0) },
        }
    }

    fn takes(&mut self, tiles: tiles::Desk<Route>) {
        if *tiles.panes().path().first().page() != Route::Aside {
            self.about = tiles.focused().page().clone();
        }
        self.tiles = tiles;
    }

    /// The address moved: the desk's print in its place where the desk reads it otherwise than
    /// it was written (a tree it cannot read).
    fn changed(&mut self, url: &str) -> Vec<Navigate<String>> {
        self.takes(tiles::parse(bare(url), &self.tiles));
        let printed = self.address();
        if printed == url {
            Vec::new()
        } else {
            vec![Navigate::Replace { url: printed }]
        }
    }

    /// The address a request names. A link in a drawn tile opens its page from that tile, in the way
    /// the tile stands in. A press outside every tile (the bar, a crumb, the palette, a key) is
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
                tiles::act(from, Act::Link(Route::parse(&href)))
            }
            None => tiles::go(bare(&href), &self.tiles),
        };
        let entry = tiles::entry(&self.tiles, &target, self.room, &measures());
        // The address carries no line: the desk acted on is kept, so its print reads as itself.
        self.takes(target);
        let url = self.address();
        match (push, entry) {
            (true, Entry::Push) => Navigate::Push { url },
            (true, Entry::Replace) | (false, _) => Navigate::Replace { url },
        }
    }

    /// The tiles as they stand once `by` is done with the divider between the tiles `line`; the
    /// same tiles where the room draws no such divider.
    fn pulled(&self, line: (u64, u64), by: Pull) -> tiles::Desk<Route> {
        tileshost::pull(&self.tiles, self.room, &measures(), line, by)
    }

    /// The drawing with a line held; keeps nothing.
    #[must_use]
    pub fn pulling(&self, line: (u64, u64), by: Pull) -> Drawing<Face> {
        drawn(&self.pulled(line, by), self.room)
    }

    /// The desk's print, `#` first.
    #[must_use]
    pub fn address(&self) -> String {
        address(&self.tiles)
    }

    #[must_use]
    pub fn tiles(&self) -> &tiles::Desk<Route> {
        &self.tiles
    }

    /// The desk as the room draws it, with what stands around it.
    #[must_use]
    pub fn drawing(&self, room: Viewport) -> Shown {
        let drawing = drawn(&self.tiles, room);
        let (own, bar): (Vec<_>, Vec<_>) = drawing
            .apps
            .iter()
            .partition(|a| a.leaf.route == Route::Aside);
        let mut shown: Vec<_> = bar.iter().map(|a| tab(a)).collect();
        let more = shown.split_off(holds(room.w).min(shown.len()));
        Shown {
            bar: Bar { shown, more },
            beside: bar
                .iter()
                .filter_map(|a| {
                    let to = beside(a)?.to_owned();
                    let label = a.leaf.label.clone();
                    Some(Beside { label, to })
                })
                .collect(),
            secretary: own.first().map_or(Secretary::Here, |a| self.secretary(a)),
            here: Face::of(self.tiles.focused().page()),
            about: Face::of(&self.about),
            kept: self.kept(),
            drawing,
        }
    }

    fn secretary(&self, aside: &App<Face>) -> Secretary {
        let own = destination::of(self.tiles.focused().page()).label
            == destination::of(&Route::Aside).label;
        let shows = match &aside.stands {
            Stands::Focused | Stands::Drawn => return Secretary::Here,
            Stands::Behind | Stands::Fits { .. } | Stands::Away if own => return Secretary::Here,
            Stands::Fits { .. } => Act::Beside(Route::Aside),
            Stands::Behind | Stands::Away => Act::Open(Route::Aside),
        };
        // Its pane comes back as it was left, which may be on a page opened from the secretary.
        let shown = tiles::act(self.tiles.clone(), shows);
        Secretary::Opens {
            to: address(&tiles::act(shown, Act::Link(Route::Aside))),
        }
    }

    fn kept(&self) -> String {
        serde_json::to_string(&Kept {
            desk: tiles::save(&self.tiles),
            about: self.about.clone(),
        })
        .expect("a kept desk's fields are strings, numbers and lists")
    }
}

fn drawn(tiles: &tiles::Desk<Route>, room: Viewport) -> Drawing<Face> {
    let apps = Route::applications();
    tileshost::draw(
        tiles,
        room,
        &Way {
            measures: measures(),
            print: &address,
            apps: &apps,
            kept: apps.len() - 1,
        },
    )
}

fn tab(app: &App<Face>) -> destination::Tab {
    let stands = match &app.stands {
        Stands::Focused => Standing::Focused,
        Stands::Drawn => Standing::Shown,
        Stands::Behind | Stands::Fits { .. } | Stands::Away => Standing::Away,
    };
    destination::tab(&app.leaf.route, app.to.clone(), stands)
}

fn beside(app: &App<Face>) -> Option<&str> {
    match &app.stands {
        Stands::Fits { beside } => Some(beside),
        Stands::Focused | Stands::Drawn | Stands::Behind | Stands::Away => None,
    }
}

/// An address without its `#`, as the layout reads it.
fn bare(url: &str) -> &str {
    url.strip_prefix('#').unwrap_or(url)
}

/// The desk's print, `#` first.
fn address(tiles: &tiles::Desk<Route>) -> String {
    format!("#{}", tiles::print(tiles))
}
