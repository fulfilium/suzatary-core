//! The places the bar offers, in its order: the one list the bar, the sheet, the crumbs and `g` read.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use tiles::Page;

use crate::route::{Kind, Route};
use crate::settings::Section;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Destination {
    pub(crate) route: Route,
    /// What a press beside a page of many things is kept under.
    pub(crate) name: &'static str,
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
    let at = |route, (name, label), part, key| Destination {
        route,
        name,
        label,
        part,
        key,
    };
    [
        at(Route::Todos, ("todos", "Todos"), Part::Places, Some('t')),
        at(
            Route::Inbox { open: None },
            ("inbox", "Inbox"),
            Part::Places,
            Some('i'),
        ),
        at(
            Route::Secretary { topics: Vec::new() },
            ("secretary", "Secretary"),
            Part::Places,
            Some('s'),
        ),
        at(
            Route::Briefing {
                date: "today".to_owned(),
            },
            ("briefings", "Briefing"),
            Part::Places,
            Some('b'),
        ),
        at(
            Route::Mail {
                query: String::new(),
                account: String::new(),
            },
            ("mail", "Mail"),
            Part::Places,
            Some('m'),
        ),
        at(
            Route::Calendar {
                date: String::new(),
            },
            ("calendar", "Calendar"),
            Part::Places,
            None,
        ),
        at(
            Route::Settings { at: Section::Top },
            ("settings", "Settings"),
            Part::App,
            None,
        ),
        at(Route::About, ("about", "About"), Part::App, None),
    ]
}

/// The root's crumb row as the bar draws it: the destinations that fit its width, in order, then
/// the ones More holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub(crate) struct Bar {
    pub(crate) shown: Vec<Tab>,
    pub(crate) more: Vec<Tab>,
}

/// A destination as the bar draws it: lit where it is the focused workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub(crate) struct Tab {
    pub(crate) label: String,
    /// `#` first.
    pub(crate) href: String,
    pub(crate) route: Route,
    pub(crate) part: Part,
    pub(crate) active: bool,
}

/// The workspace whose declared home is `home`, as the bar draws it.
#[must_use]
pub(crate) fn tab(home: &Route, active: bool) -> Tab {
    let d = of(home);
    Tab {
        label: d.label.to_owned(),
        href: d.route.href(),
        route: d.route,
        part: d.part,
        active,
    }
}

/// The word a crumb names a page by: a page of its own kind by what it is, a workspace's home by
/// the bar's word for its workspace.
#[must_use]
pub(crate) fn word(route: &Route) -> &'static str {
    match route {
        Route::Todo { .. } => "Todo",
        Route::Message { .. } => "Message",
        Route::Thread { .. } => "Thread",
        Route::Briefing { .. } => "Briefing",
        Route::Conversation { .. } => "Conversation",
        Route::Conversations => "Conversations",
        Route::Memory => "Memory",
        Route::Aside { .. } => "Secretary",
        Route::Todos
        | Route::Add { .. }
        | Route::Typst { .. }
        | Route::Inbox { .. }
        | Route::Mail { .. }
        | Route::About
        | Route::Settings { .. }
        | Route::Briefings
        | Route::Calendar { .. }
        | Route::Secretary { .. }
        | Route::Unknown { .. } => of(route).label,
    }
}

/// The list a page is read from and takes the place of, since the two are one kind of tile: its way
/// back where no page stands before it.
#[must_use]
pub(crate) fn parent(route: &Route) -> Option<Route> {
    let mail = || Route::Mail {
        query: String::new(),
        account: String::new(),
    };
    match route {
        Route::Message { .. } | Route::Thread { .. } => Some(mail()),
        Route::Briefing { .. } => Some(Route::Briefings),
        Route::Todos
        | Route::Add { .. }
        | Route::Todo { .. }
        | Route::Typst { .. }
        | Route::Inbox { .. }
        | Route::Mail { .. }
        | Route::About
        | Route::Settings { .. }
        | Route::Briefings
        | Route::Calendar { .. }
        | Route::Secretary { .. }
        | Route::Memory
        | Route::Conversations
        | Route::Conversation { .. }
        | Route::Aside { .. }
        | Route::Unknown { .. } => None,
    }
}

/// The destination an address belongs to where no path says which: that of the page the secretary
/// is about for the secretary beside a page, the list's where it is about no page.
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
        Kind::Aside => route.subject().map_or(todos, |s| of(&s)),
        Kind::Todos | Kind::Todo => todos,
        Kind::Inbox => inbox,
        Kind::Secretary | Kind::Conversation => secretary,
        Kind::Briefings => briefing,
        Kind::Mail => mail,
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
