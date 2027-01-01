//! The app's desktop: a `tileshost::Stage` of its pages, and how each open page was last asked to be
//! read.

use std::collections::BTreeMap;

use components::{Application, Panel};
use prosopon::Never;
use serde::{Deserialize, Serialize};
use tiles::{Address, Measures, Px, Saved, Size};
use tileshost::{Dressed, Press, Rules, Stage, Step};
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

/// What the desk is told. A link that only says how its page is read moves no window, so the desk hears each press and
/// each address beside the stage.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "DeskPosted")]
pub enum Posted {
    Knows { index: Index },
    Arrived { address: String },
    Pressed { press: Press },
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
    route: Route,
    fold: Fold,
}

impl Face {
    fn of(route: Route) -> Face {
        Face {
            href: route.href(),
            fold: route.page().fold(),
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
    #[must_use]
    pub fn shown(&self) -> Shown {
        let focused = self.stage.desktop().focused();
        Shown {
            here: Face::of(self.asks.asked(focused).route),
            focused: focused.leaf().href,
        }
    }

    fn pressed(&mut self, press: &Press) {
        match press {
            Press::Link { from, link } => {
                let from = Page::parse(from);
                self.asks.hears(from.as_ref(), Route::parse(link));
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
    }

    /// Nothing is kept of how a page that is closed was read.
    fn lets_go(&mut self) {
        let desktop = self.stage.desktop();
        self.asks
            .of
            .retain(|a| !desktop.around(&a.route.page()).is_empty());
    }
}

impl tileshost::Desk for Desk {
    type Page = Page;
    /// How a page is read.
    type Told = Asked;
    type Act = Never;
    type Posted = Posted;

    /// The desktop the device kept, or the todos alone where it kept none this build reads.
    fn open(kept: Option<&str>, _: &str) -> Desk {
        let kept = kept.and_then(|k| serde_json::from_str::<Kept>(k).ok());
        let (desktop, asks) = kept.map(|k| (k.desktop, k.asks)).unzip();
        Desk {
            stage: Stage::restored(desktop, &Page::Todos, RULES),
            asks: asks.unwrap_or_default(),
            index: Index::default(),
        }
    }

    fn stage(&self) -> &Stage<Page> {
        &self.stage
    }

    /// What the last step closed is forgotten before the next one can open it again.
    fn stage_mut(&mut self) -> &mut Stage<Page> {
        self.lets_go();
        &mut self.stage
    }

    fn name(&self, page: &Page) -> String {
        let known = self.index.names.get(&page.print()).cloned();
        known.unwrap_or_else(|| destination::word(page))
    }

    fn told(&self, page: &Page) -> Asked {
        if self.stage.desktop().around(page).is_empty() {
            return Asks::default().asked(page);
        }
        self.asks.asked(page)
    }

    fn does(&mut self, act: Never) -> Option<Step> {
        match act {}
    }

    fn posted(&mut self, posted: Posted) {
        match posted {
            Posted::Knows { index } => self.index = index,
            // The address of a whole desktop says nothing of how a page is read.
            Posted::Arrived { address } if address.contains('~') => {}
            Posted::Arrived { address } => self.asks.hears(None, Route::parse(&address)),
            Posted::Pressed { press } => self.pressed(&press),
        }
    }

    fn kept(&self) -> Option<String> {
        serde_json::to_string(&Kept {
            desktop: self.stage.saved(),
            asks: self.asks.clone(),
        })
        .ok()
    }

    fn things(&self, list: &Page) -> Vec<Page> {
        let things = self.index.lists.get(&list.print());
        let things = things.into_iter().flatten();
        things.filter_map(|print| Page::parse(print)).collect()
    }

    fn applications(&self) -> Vec<Application> {
        let all = destination::all().into_iter();
        all.map(|place| place.application(Panel::None)).collect()
    }
}
