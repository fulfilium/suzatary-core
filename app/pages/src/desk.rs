//! The app's desktop: a `tileshost::Stage` of its pages, and how each open page was last asked to be
//! read.

use std::collections::BTreeMap;

use components::{Listed, Opened};
use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use tiles::{Address, Measures, Px, Saved, Size, application};
use tileshost::{
    Answer, Drawing, Dressed, Followed, Front, HomeStands, Press, Rules, Stage, Standing, Step,
    Touch,
};
use ts_rs::TS;

use crate::destination;
use crate::measure;
use crate::route::{Fold, Page, Route};

const RULES: Rules = Rules {
    measures: Measures {
        divider: Px(measure::DIVIDER),
        bar: Px(measure::DIVIDER),
        names: Px(measure::NAMES),
        easy: Size {
            w: Px(340),
            h: Px(420),
        },
        tight: Size {
            w: Px(210),
            h: Px(150),
        },
        tall: Px(measure::LIST),
    },
    tap: Px(measure::TAP),
    keep: 8,
};

#[derive(Debug, Clone)]
pub struct Desk {
    stage: Stage<Page>,
    asks: Asks,
    index: Index,
}

/// What the pages are called, and the things each list shows, in its order. A page is named by its `Address`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "DeskIndex")]
pub struct Index {
    pub(crate) names: BTreeMap<String, String>,
    pub(crate) lists: BTreeMap<String, Vec<String>>,
}

impl Index {
    fn name(&self, page: &Page) -> String {
        let known = self.names.get(&page.print()).cloned();
        known.unwrap_or_else(|| destination::word(page))
    }

    fn things(&self, list: &Page) -> Vec<Page> {
        let things = self.lists.get(&list.print());
        let things = things.into_iter().flatten();
        things.filter_map(|print| Page::parse(print)).collect()
    }
}

/// What the bar draws of the desktop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson)]
pub struct Beside {
    pub(crate) line: Standing,
    /// The page in focus.
    pub(crate) at: String,
    pub(crate) open: Vec<Opened>,
}

/// What the device keeps of a desk.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    desktop: Saved<Page>,
    asks: Asks,
}

/// The open pages a link asked to be read in some way: each once, by a link that says more than its page.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Asks {
    of: Vec<Asked>,
    /// How many links from elsewhere asked.
    times: u32,
}

/// How a page is read. Two links from elsewhere that say the same differ in `nth`, so the second is heard too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "DeskAsked")]
pub struct Asked {
    pub route: Route,
    pub nth: u32,
}

impl Asks {
    fn asked(&self, page: &Page) -> Asked {
        let said = self.of.iter().find(|a| a.route.page() == *page);
        said.cloned().unwrap_or_else(|| Asked {
            route: page.clone().into(),
            nth: 0,
        })
    }

    /// A link followed, in the page `from` where it was in one. In its own page a link is how that page is read from now
    /// on, a plain one too. From elsewhere one that says where to look is heard each time, and a plain one only goes there.
    fn hears(&mut self, from: Option<&Page>, link: Route) {
        let page = link.page();
        match (from == Some(&page), says_more(&link)) {
            (true, _) => {
                let Asked { nth, .. } = self.asked(&page);
                self.becomes(Asked { route: link, nth });
            }
            (false, true) => {
                self.times += 1;
                let nth = self.times;
                self.becomes(Asked { route: link, nth });
            }
            (false, false) => {}
        }
    }

    fn becomes(&mut self, asked: Asked) {
        let page = asked.route.page();
        self.of.retain(|a| a.route.page() != page);
        if says_more(&asked.route) {
            self.of.push(asked);
        }
    }
}

/// Whether a link says where to look in its page.
fn says_more(link: &Route) -> bool {
    *link != Route::from(link.page())
}

/// What the app adds to each leaf the host draws.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "DeskLeaf")]
pub struct Face {
    href: String,
    label: String,
    route: Route,
    fold: Fold,
}

impl Face {
    fn of(route: Route) -> Face {
        let page = route.page();
        Face {
            href: route.href(),
            label: destination::word(&page),
            fold: page.fold(),
            route,
        }
    }

    #[must_use]
    pub fn href(&self) -> &str {
        &self.href
    }
}

impl Dressed for Page {
    type Leaf = Face;

    fn leaf(&self) -> Face {
        Face::of(self.clone().into())
    }
}

/// What stands around the windows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "DeskShown")]
pub struct Shown {
    /// The page in focus, as it is read.
    pub here: Face,
    /// That page's own `href`.
    pub focused: String,
}

impl Desk {
    /// The desktop the device kept, or the todos alone where it kept none this build reads.
    #[must_use]
    pub fn new(kept: Option<&str>) -> Desk {
        let kept = kept.and_then(|k| serde_json::from_str::<Kept>(k).ok());
        let (desktop, asks) = kept.map(|k| (k.desktop, k.asks)).unzip();
        let mut desk = Desk {
            stage: Stage::restored(desktop, &Page::Todos, RULES),
            asks: asks.unwrap_or_default(),
            index: Index::default(),
        };
        desk.lets_go();
        desk
    }

    /// What the device keeps, as `new` takes it.
    ///
    /// # Errors
    /// Never: it is plain data.
    pub fn kept(&self) -> serde_json::Result<String> {
        serde_json::to_string(&Kept {
            desktop: self.stage.saved(),
            asks: self.asks.clone(),
        })
    }

    #[must_use]
    pub const fn stage(&self) -> &Stage<Page> {
        &self.stage
    }

    /// `Stage::arrives`. An address that is a page's own is a link from elsewhere.
    pub fn arrives(&mut self, address: &str, before: Option<&str>, front: Front) -> String {
        let print = self.stage.arrives(address, before, front);
        if !address.contains('~') {
            self.asks.hears(None, Route::parse(address));
        }
        self.lets_go();
        print
    }

    pub fn room(&mut self, size: Size, home: HomeStands) {
        self.stage.room(size, home);
    }

    /// `Stage::pressed`. A link that only says how its page is read moves nothing, and `asked` tells it.
    pub fn pressed(&mut self, press: &Press) -> Option<Step> {
        let step = self.stage.pressed(press);
        match press {
            Press::Link { from, link } => {
                self.asks
                    .hears(Page::parse(from).as_ref(), Route::parse(link));
            }
            Press::Open { page } => self.asks.hears(None, Route::parse(page)),
            Press::Go { .. }
            | Press::Close { .. }
            | Press::TakeOut { .. }
            | Press::Home
            | Press::Up
            | Press::Turn { .. }
            | Press::Fill { .. } => {}
        }
        self.lets_go();
        step
    }

    /// `Stage::followed`, whose address also says how the page is read: a new tab has only the address.
    #[must_use]
    pub fn followed(&self, from: &str, link: &str) -> Followed {
        match self.stage.followed(from, link) {
            Followed::Leads {
                press: press @ Press::Link { .. },
                ..
            } => Followed::Leads {
                address: bare(&Route::parse(link).href()).to_owned(),
                press,
            },
            other @ (Followed::Leads { .. } | Followed::Nowhere) => other,
        }
    }

    pub fn touched(&mut self, touch: &Touch) -> Answer {
        let answer = self.stage.touched(touch);
        self.lets_go();
        answer
    }

    #[must_use]
    pub fn drawing(&self) -> Drawing<Face> {
        let mut drawing = self.stage.drawing();
        let windows = drawing.windows.iter_mut();
        let drawn = windows.flat_map(|w| {
            let names = w.names.iter_mut().map(|n| &mut n.leaf);
            names.chain(w.pages.iter_mut().map(|p| &mut p.leaf))
        });
        let open = drawing.open.iter_mut().map(|n| &mut n.leaf);
        let out = drawing.out.iter_mut().map(|o| &mut o.leaf);
        for leaf in drawn.chain(open).chain(out) {
            leaf.label = self.index.name(&leaf.route.page());
        }
        drawing
    }

    pub fn knows(&mut self, index: Index) {
        self.index = index;
    }

    #[must_use]
    pub fn beside(&self) -> Beside {
        let desktop = self.stage.desktop();
        let drawing = self.stage.drawing();
        let pages = drawing.open.iter().map(|name| name.leaf.route.page());
        let open = pages.map(|page| Opened {
            under: application(&page).leaf().href,
            page: Listed {
                name: self.index.name(&page),
                href: page.leaf().href,
            },
        });
        Beside {
            line: self
                .stage
                .standing(|list| self.index.things(list), |page| self.index.name(page)),
            at: desktop.focused().print(),
            open: open.collect(),
        }
    }

    /// How the page at `address` is read.
    #[must_use]
    pub fn asked(&self, address: &str) -> Asked {
        self.asks.asked(&Route::parse(address).page())
    }

    #[must_use]
    pub fn shown(&self) -> Shown {
        let focused = self.stage.desktop().focused();
        Shown {
            here: Face::of(self.asks.asked(focused).route),
            focused: focused.leaf().href,
        }
    }

    /// Nothing is kept of how a page that is closed was read.
    fn lets_go(&mut self) {
        let desktop = self.stage.desktop();
        self.asks
            .of
            .retain(|a| !desktop.around(&a.route.page()).is_empty());
    }
}

/// An address without its `#`, as the desktop reads it.
fn bare(href: &str) -> &str {
    href.strip_prefix('#').unwrap_or(href)
}
