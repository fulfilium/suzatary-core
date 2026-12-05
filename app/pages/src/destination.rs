//! The places the bar offers, in its order: the one list the bar, the sheet, the crumbs and `g` read.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use tiles::Page;

use crate::route::{Kind, Route};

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
            Route::Secretary {
                refs: Vec::new(),
                topics: Vec::new(),
                focus: false,
            },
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
        at(Route::Settings, ("settings", "Settings"), Part::App, None),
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
    /// The address of the tree focused on this workspace, `#` first: a tap returns to the pages
    /// opened there.
    pub(crate) href: String,
    pub(crate) route: Route,
    pub(crate) part: Part,
    pub(crate) active: bool,
}

/// The destination whose workspace `page` stands in, as the bar draws it: at `href`, and lit where
/// the workspace is drawn.
#[must_use]
pub(crate) fn tab(page: &Route, href: String, active: bool) -> Tab {
    let d = of(page);
    Tab {
        label: d.label.to_owned(),
        href,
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
        Route::NewTopic => "New topic",
        Route::Memory => "Memory",
        Route::Aside { .. } => "Secretary",
        Route::Todos
        | Route::Add { .. }
        | Route::Typst { .. }
        | Route::Inbox { .. }
        | Route::Mail { .. }
        | Route::About
        | Route::Settings
        | Route::Briefings
        | Route::Calendar { .. }
        | Route::Secretary { .. }
        | Route::Unknown { .. } => of(route).label,
    }
}

/// The destination whose workspace a route stands in: the secretary beside a page stands in that
/// page's, or the list's where it is about no page.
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
    // The one list of places: every destination is a route that parses back to itself, and the
    // bar lights exactly the workspace an address stands in, for every link that exists.

    use tiles::{Px, Viewport};
    use viewtree::{Navigate, Program};

    use super::{Part, all, of};
    use crate::desk::{Desk, Model, Msg};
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

    #[derive(serde::Deserialize)]
    struct Link {
        link: String,
    }

    #[test]
    fn the_bar_lights_the_workspace_alone() {
        let links: Vec<Link> =
            serde_json::from_str(include_str!("../tests/links.json")).expect("a list of links");
        for Link { link } in links {
            let mut desk = Model::new().expect("the destinations are a home");
            let mut moves = Desk::update(&mut desk, Msg::Changed(link.clone()));
            while let Some(m) = moves.pop() {
                let (Navigate::Push { url } | Navigate::Replace { url }) = m;
                moves.extend(Desk::update(&mut desk, Msg::Changed(url)));
            }
            for w in [412, 1200] {
                let bar = desk
                    .drawing(Viewport {
                        w: Px(w),
                        h: Px(800),
                    })
                    .bar;
                let all_tabs: Vec<_> = bar.shown.into_iter().chain(bar.more).collect();
                let routes: Vec<Route> = all_tabs.iter().map(|t| t.route.clone()).collect();
                assert_eq!(routes, Route::destinations().to_vec(), "{link} at {w}");
                let lit: Vec<Route> = all_tabs
                    .into_iter()
                    .filter(|t| t.active)
                    .map(|t| t.route)
                    .collect();
                assert_eq!(lit, vec![of(desk.tiles().focused().page()).route], "{link}");
            }
        }
    }
}
