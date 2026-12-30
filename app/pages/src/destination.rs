//! The places the bar offers, in its order: the one list the bar, the sheet, the crumbs and `g` read.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use tiles::Page;

use crate::route::{Kind, Route};
use crate::settings::Section;

/// The date that names today's briefing in an address.
pub(crate) const TODAY: &str = "today";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Destination {
    pub(crate) route: Route,
    pub(crate) label: &'static str,
    pub(crate) part: Part,
    /// The key that goes there after `g`, if one does.
    pub(crate) key: Option<char>,
}

/// Where the More sheet offers a destination the bar has no room for: with the places, or in the
/// sheet's part about this app itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "BarPart")]
pub(crate) enum Part {
    Places,
    App,
}

/// In the bar's order, which the root's children keep. Briefing is today's briefing; the list of
/// earlier days is one tap back from it.
#[must_use]
pub(crate) fn all() -> [Destination; 8] {
    let at = |route, label, part, key| Destination {
        route,
        label,
        part,
        key,
    };
    [
        at(Route::Todos, "Todos", Part::Places, Some('t')),
        at(
            Route::Inbox { open: None },
            "Inbox",
            Part::Places,
            Some('i'),
        ),
        at(
            Route::Secretary { topics: Vec::new() },
            "Secretary",
            Part::Places,
            Some('s'),
        ),
        at(
            Route::Briefing {
                date: TODAY.to_owned(),
            },
            "Briefing",
            Part::Places,
            Some('b'),
        ),
        at(
            Route::Mail {
                query: String::new(),
                account: String::new(),
            },
            "Mail",
            Part::Places,
            Some('m'),
        ),
        at(
            Route::Calendar {
                date: String::new(),
            },
            "Calendar",
            Part::Places,
            None,
        ),
        at(
            Route::Settings { at: Section::Top },
            "Settings",
            Part::App,
            None,
        ),
        at(Route::About, "About", Part::App, None),
    ]
}

/// The bar: the destinations that fit its width, in order, then the ones More holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub(crate) struct Bar {
    pub(crate) shown: Vec<Tab>,
    pub(crate) more: Vec<Tab>,
}

/// A destination as the bar draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub(crate) struct Tab {
    pub(crate) label: String,
    /// `#` first: the application's first page, whose press opens the application as the person left it.
    pub(crate) href: String,
    pub(crate) route: Route,
    pub(crate) part: Part,
    pub(crate) stands: Standing,
}

/// The destination whose first page is `first`, as the bar draws it.
#[must_use]
pub(crate) fn tab(first: &Route, stands: Standing) -> Tab {
    let d = of(first);
    Tab {
        label: d.label.to_owned(),
        href: first.href(),
        route: d.route,
        part: d.part,
        stands,
    }
}

/// Where a destination stands: in the focused pane, in another pane on the screen, or on neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "TabStanding")]
pub(crate) enum Standing {
    Focused,
    Shown,
    Away,
}

/// The word a crumb names a page by: a page of its own kind by what it is, a day's briefing by its
/// date, an application's first page by the bar's word.
#[must_use]
pub(crate) fn word(route: &Route) -> String {
    match route {
        Route::Todo { .. } => "Todo",
        Route::Typst { .. } => "Typst",
        Route::Message { .. } => "Message",
        Route::Thread { .. } => "Thread",
        Route::Briefing { date } if date != TODAY => date,
        Route::Briefings => "Earlier briefings",
        Route::Conversation { .. } => "Conversation",
        Route::Conversations => "Conversations",
        Route::Memory => "Memory",
        Route::Aside => "Secretary",
        Route::Talk { .. } => "Talk",
        Route::Todos
        | Route::Add { .. }
        | Route::Inbox { .. }
        | Route::Mail { .. }
        | Route::About
        | Route::Settings { .. }
        | Route::Briefing { .. }
        | Route::Calendar { .. }
        | Route::Secretary { .. }
        | Route::Unknown { .. } => of(route).label,
    }
    .to_owned()
}

/// The destination a page belongs to by what it is, whatever way led to it.
#[must_use]
pub(crate) fn of(route: &Route) -> Destination {
    let [
        todos,
        inbox,
        secretary,
        briefing,
        mail,
        calendar,
        settings,
        about,
    ] = all();
    match route.kind() {
        Kind::Todos | Kind::Typst | Kind::Todo | Kind::Unknown => todos,
        Kind::Inbox => inbox,
        Kind::Secretary
        | Kind::Conversations
        | Kind::Conversation
        | Kind::Memory
        | Kind::Aside
        | Kind::Talk => secretary,
        Kind::Briefing | Kind::Briefings => briefing,
        Kind::Mail | Kind::Message => mail,
        Kind::Calendar => calendar,
        Kind::Settings => settings,
        Kind::About => about,
    }
}

#[cfg(test)]
mod tests {
    // The one list of places: every destination is a route that parses back to itself.

    use super::{Part, all};
    use crate::route::Route;

    #[test]
    fn every_destination_is_a_route_that_parses() {
        for d in all() {
            assert_eq!(Route::parse(&d.route.href()), d.route, "{}", d.label);
        }
        let rank = |p: &Part| match p {
            Part::Places => 0,
            Part::App => 1,
        };
        let parts: Vec<u8> = all().iter().map(|d| rank(&d.part)).collect();
        assert!(parts.is_sorted(), "the places first, then the app's");
    }
}
