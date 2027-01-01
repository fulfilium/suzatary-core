use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::destination::{self, Bar, Part, Tab};

/// Light, dark, or the machine's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
enum Theme {
    Auto,
    Light,
    Dark,
}

/// A place in the bar or the sheet; `count` is how many things wait there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "NavItem")]
struct Item {
    label: String,
    href: String,
    stands: destination::Standing,
    count: u32,
}

/// A chain the sheet offers: `name` is the chain, `label` the owner's word for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "NavPick")]
struct Pick {
    name: String,
    label: String,
    here: bool,
}

/// A chain the box serves, and whether the tab is on it.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(rename = "NavServed")]
struct Served {
    name: String,
    here: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "NavMore")]
struct More {
    /// A place in the sheet is the one lit.
    on: bool,
    open: bool,
    picks: Vec<Pick>,
    places: Vec<Item>,
    app: Vec<Item>,
    theme: Theme,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "NavView")]
pub(crate) struct Nav {
    tabs: Vec<Item>,
    more: More,
}

/// What the sheet's state and the tab hold, beside which tab the page stands in.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(rename = "NavStanding")]
pub(crate) struct Standing {
    waiting: u32,
    picks: Vec<Served>,
    open: bool,
    theme: Theme,
}

impl Nav {
    /// The inbox's place carries the count of what waits, and More holds the destinations the bar
    /// has no room for. The picks are offered only where more than one chain is served.
    pub(crate) fn of(bar: &Bar, standing: Standing) -> Nav {
        let item = |tab: &Tab| Item {
            label: tab.label.clone(),
            href: tab.href.clone(),
            stands: tab.stands,
            count: if matches!(tab.route, crate::route::Route::Inbox { .. }) {
                standing.waiting
            } else {
                0
            },
        };
        let part = |p: Part| {
            bar.more
                .iter()
                .filter(|t| t.part == p)
                .map(item)
                .collect::<Vec<_>>()
        };
        Nav {
            tabs: bar.shown.iter().map(item).collect(),
            more: More {
                on: bar
                    .more
                    .iter()
                    .any(|t| t.stands == destination::Standing::Focused),
                open: standing.open,
                picks: standing
                    .picks
                    .into_iter()
                    .map(|s| Pick {
                        label: suzatary_base::chains::spoken(&s.name).to_owned(),
                        name: s.name,
                        here: s.here,
                    })
                    .collect(),
                places: part(Part::Places),
                app: part(Part::App),
                theme: standing.theme,
            },
        }
    }
}
