//! The bar and the More sheet, as the header draws them from the desk's destinations.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::destination::{Part, Tab};

/// Light, dark, or the machine's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Theme {
    Auto,
    Light,
    Dark,
}

/// A place in the bar or the sheet; `count` is how many things wait there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "NavItem")]
pub(crate) struct Item {
    label: String,
    href: String,
    active: bool,
    count: u32,
}

/// A chain the sheet offers: `name` is the chain, `label` the owner's word for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "NavPick")]
pub(crate) struct Pick {
    name: String,
    label: String,
    here: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "NavMore")]
pub(crate) struct More {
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

/// What the sheet's state and the tab hold, beside the desk's bar.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(rename = "NavStanding")]
pub(crate) struct Standing {
    pub(crate) waiting: u32,
    pub(crate) picks: Vec<Pick>,
    pub(crate) open: bool,
    pub(crate) theme: Theme,
}

impl Nav {
    /// The inbox's place carries the count of what waits; the picks are offered only where more
    /// than one chain is served.
    pub(crate) fn of(bar: &[Tab], standing: Standing) -> Nav {
        let item = |tab: &Tab| Item {
            label: tab.label.clone(),
            href: tab.href.clone(),
            active: tab.active,
            count: if matches!(tab.route, crate::route::Route::Inbox { .. }) {
                standing.waiting
            } else {
                0
            },
        };
        let part = |p: Part| {
            bar.iter()
                .filter(|t| t.part == p)
                .map(item)
                .collect::<Vec<_>>()
        };
        Nav {
            tabs: part(Part::Bar),
            more: More {
                on: bar.iter().any(|t| t.part != Part::Bar && t.active),
                open: standing.open,
                picks: standing.picks,
                places: part(Part::Places),
                app: part(Part::App),
                theme: standing.theme,
            },
        }
    }
}
